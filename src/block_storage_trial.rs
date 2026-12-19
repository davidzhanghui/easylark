//! Isolated shadow format. Never opened by the production Store.
//! Stable IDs live outside Block.id, which is regenerated on JSON decode.
use crate::model::{Block, DocContent};
use crate::store::{new_uuid, Store, DB_FILE};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use std::sync::Arc;

fn init(c: &Connection) -> Result<()> {
    c.execute_batch(
        "CREATE TABLE trial_docs(id TEXT PRIMARY KEY, rev INTEGER NOT NULL);
        CREATE TABLE trial_blocks(doc TEXT, bid TEXT, pos INTEGER, body TEXT, UNIQUE(doc,bid));
        CREATE INDEX trial_order ON trial_blocks(doc,pos);
        CREATE VIRTUAL TABLE trial_fts USING fts5(plain,tokenize='trigram');",
    )?;
    Ok(())
}

// One transaction per coalesced group, including its revision and search index.
fn apply(c: &mut Connection, doc: &str, rev: i64, changes: &[(&str, i64, Option<&Block>)]) -> Result<()> {
    let tx = c.transaction()?;
    if rev == 0 {
        tx.execute("INSERT INTO trial_docs VALUES(?1,0)", [doc])?;
    }
    ensure!(tx.execute("UPDATE trial_docs SET rev=rev+1 WHERE id=?1 AND rev=?2", params![doc, rev])? == 1, "stale revision");
    for &(bid, pos, block) in changes {
        tx.execute("DELETE FROM trial_fts WHERE rowid=(SELECT rowid FROM trial_blocks WHERE doc=?1 AND bid=?2)", params![doc, bid])?;
        if let Some(b) = block {
            let mut raw = b.try_to_value()?;
            crate::assets::refs_out(&mut raw);
            let row: i64 = tx.query_row(
                "INSERT INTO trial_blocks VALUES(?1,?2,?3,?4)
                ON CONFLICT(doc,bid) DO UPDATE SET pos=excluded.pos,body=excluded.body RETURNING rowid",
                params![doc, bid, pos, raw.to_string()],
                |r| r.get(0),
            )?;
            tx.execute("INSERT INTO trial_fts(rowid,plain) VALUES(?1,?2)", params![row, b.plain_text()])?;
        } else {
            tx.execute("DELETE FROM trial_blocks WHERE doc=?1 AND bid=?2", params![doc, bid])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn seed(c: &mut Connection, doc: &DocContent) -> Result<Vec<String>> {
    let ids: Vec<_> = doc.blocks.iter().map(|_| new_uuid()).collect();
    let changes: Vec<_> = doc.blocks.iter().enumerate().map(|(i, b)| (ids[i].as_str(), i as i64 * 1024, Some(b.as_ref()))).collect();
    apply(c, "doc", 0, &changes)?;
    Ok(ids)
}

fn restore(c: &Connection) -> Result<DocContent> {
    let mut st = c.prepare("SELECT body FROM trial_blocks WHERE doc='doc' ORDER BY pos,bid")?;
    let mut blocks = vec![];
    for item in st.query_map([], |r| r.get::<_, String>(0))? {
        let mut value = serde_json::from_str(&item?)?;
        crate::assets::refs_in(&mut value);
        blocks.push(Block::from_value(value));
    }
    Ok(DocContent::from_blocks(blocks))
}

#[test]
fn shadow_roundtrip_and_atomic_index() -> Result<()> {
    let mut c = Connection::open_in_memory()?;
    init(&c)?;
    let original = DocContent::from_blocks(vec![Block::text("第一段"), Block::text("第二段")]);
    let ids = seed(&mut c, &original)?;
    assert_eq!(restore(&c)?.try_to_json()?, original.try_to_json()?);
    let a = Block::text("改写甲段");
    let b = Block::text("改写乙段");
    let edits = [(ids[1].as_str(), 3072, Some(&a)), (ids[2].as_str(), 2048, Some(&b))];
    c.execute_batch("CREATE TRIGGER stop_second BEFORE UPDATE ON trial_blocks WHEN old.pos=2048 BEGIN SELECT RAISE(ABORT,'interrupted'); END;")?;
    assert!(apply(&mut c, "doc", 1, &edits).is_err());
    let matches = |q: &str| c.query_row("SELECT count(*) FROM trial_fts WHERE trial_fts MATCH ?1", [q], |r| r.get::<_, i64>(0));
    assert_eq!(matches("第一段")?, 1);
    assert_eq!(matches("改写甲")?, 0);
    assert_eq!(restore(&c)?.try_to_json()?, original.try_to_json()?);
    c.execute_batch("DROP TRIGGER stop_second")?;
    apply(&mut c, "doc", 1, &edits)?;
    assert!(apply(&mut c, "doc", 1, &edits).is_err());
    assert_eq!(restore(&c)?.plain_text(), "\n改写乙段\n改写甲段");
    apply(&mut c, "doc", 2, &[(&ids[1], 0, None)])?;
    assert_eq!(restore(&c)?.plain_text(), "\n改写乙段");
    Ok(())
}

#[test]
#[ignore = "isolated WAL benchmark"]
fn million_character_wal() -> Result<()> {
    let root = std::env::temp_dir().join(new_uuid());
    let store = Store::open_in(&root)?;
    let mut doc = DocContent::from_blocks((0..1000).map(|i| Block::text(&format!("{i:04}{}", "文档测试".repeat(249)))).collect());
    let id = store.create(None, &doc);
    let mut c = Connection::open(root.join(DB_FILE))?;
    init(&c)?;
    let ids = seed(&mut c, &doc)?;
    let wal = || std::fs::metadata(root.join(format!("{DB_FILE}-wal"))).map(|m| m.len());
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
    doc.blocks[500] = Arc::new(Block::text(&"修改测试".repeat(250)));
    store.save(&id, &doc);
    ensure!(store.flush() && store.write_error_count() == 0);
    let full = wal()?;
    c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)")?;
    apply(&mut c, "doc", 1, &[(&ids[500], 500 * 1024, Some(&doc.blocks[500]))])?;
    let delta = wal()?;
    println!("WAL full={full} delta={delta}");
    assert_eq!(restore(&c)?.try_to_json()?, store.load(&id).unwrap().0.try_to_json()?);
    assert!(delta * 5 <= full);
    drop(c);
    store.shutdown();
    drop(store);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
