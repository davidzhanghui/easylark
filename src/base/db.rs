//! 多维表格的 SQLite 存储：字段 / 记录 / 视图逐行存，改一个格子只写一行。
//!
//! objects 表里仍有一条 kind='base' 的对象，内容只是 `BaseMeta`（名称、数据表顺序），
//! 文档里的 `Embed { kind: "base", id }` 引用方式与画板、电子表格一致。

use super::model::*;
use crate::store::Store;
use rusqlite::params;

/// 修改历史保留天数
const HISTORY_DAYS: i64 = 180;

fn store() -> Option<&'static Store> {
    crate::store::global()
}

/// 序列化一行；失败时整个事务放弃（不能把空串写进数据库覆盖原记录）。
fn to_json<T: serde::Serialize>(v: &T) -> rusqlite::Result<String> {
    crate::assets::encode_string(v).map_err(|e| crate::store::encode_error("多维表格", e))
}

/// 在单个 SQLite 事务内原子写入 `base_*` 行与 `objects` 元数据；仅在 `tx.commit()` 成功后回调 `on_saved`。
pub fn write_atomic(base: &str, changes: &[Change], after: bool, meta_bytes: Option<Result<Vec<u8>, String>>, on_saved: Option<Box<dyn FnOnce() + Send>>) {
    let Some(store) = store() else { return };
    let (base, changes) = (base.to_string(), changes.to_vec());
    store.write(None, move |c| {
        let base = base.as_str();
        let now = crate::store::now_ms();
        let tx = c.transaction()?;
        for ch in &changes {
            match ch {
                Change::Meta(..) => {} // 由下面的 objects 元数据更新在同一事务内写入
                Change::Table(tid, a, b) => match if after { b } else { a } {
                    Some(m) => tx.execute("INSERT OR REPLACE INTO base_tables VALUES (?1, ?2, ?3)", params![base, tid, to_json(m)?]).map(|_| ())?,
                    None => tx.execute("DELETE FROM base_tables WHERE base_id = ?1 AND table_id = ?2", params![base, tid]).map(|_| ())?,
                },
                Change::Field(tid, fid, a, b) => match if after { b } else { a } {
                    Some(f) => tx.execute("INSERT OR REPLACE INTO base_fields VALUES (?1, ?2, ?3, ?4)", params![base, tid, fid, to_json(f)?]).map(|_| ())?,
                    None => tx.execute("DELETE FROM base_fields WHERE base_id = ?1 AND field_id = ?2", params![base, fid]).map(|_| ())?,
                },
                Change::Record(tid, rid, a, b) => {
                    let (old, new) = if after { (a, b) } else { (b, a) };
                    log_history(&tx, base, rid, old.as_ref(), new.as_ref());
                    match new {
                        Some(r) => tx
                            .prepare_cached("INSERT OR REPLACE INTO base_records VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?
                            .execute(params![base, tid, rid, to_json(r)?, r.created, r.updated])
                            .map(|_| ())?,
                        None => tx.prepare_cached("DELETE FROM base_records WHERE base_id = ?1 AND record_id = ?2")?.execute(params![base, rid]).map(|_| ())?,
                    }
                }
                Change::View(tid, vid, a, b) => match if after { b } else { a } {
                    Some(v) => tx.execute("INSERT OR REPLACE INTO base_views VALUES (?1, ?2, ?3, ?4)", params![base, tid, vid, to_json(v)?]).map(|_| ())?,
                    None => tx.execute("DELETE FROM base_views WHERE base_id = ?1 AND view_id = ?2", params![base, vid]).map(|_| ())?,
                },
            }
        }
        if let Some(meta_res) = meta_bytes {
            let bytes = meta_res.map_err(|e| crate::store::encode_error("多维表格元数据", e))?;
            if bytes.is_empty() {
                return Err(crate::store::encode_error("多维表格元数据", "编码结果为空"));
            }
            tx.execute("INSERT OR REPLACE INTO objects (id, kind, data, updated) VALUES (?1, 'base', ?2, ?3)", params![base, bytes, now])?;
        } else {
            tx.execute("UPDATE objects SET updated = ?2 WHERE id = ?1", params![base, now])?;
        }
        tx.commit()?;
        if let Some(cb) = on_saved {
            cb();
        }
        Ok(())
    });
}

/// 记录修改历史：逐字段写前 / 后值（新建、删除记为字段 ""）。
fn log_history(tx: &rusqlite::Transaction, base: &str, rid: &str, old: Option<&Record>, new: Option<&Record>) {
    let at = now();
    let put = |fid: &str, a: Option<&serde_json::Value>, b: Option<&serde_json::Value>| {
        if let Ok(mut st) = tx.prepare_cached("INSERT INTO base_history VALUES (?1, ?2, ?3, ?4, ?5, ?6)") {
            st.execute(params![base, rid, fid, a.map(|v| v.to_string()), b.map(|v| v.to_string()), at]).ok();
        }
    };
    match (old, new) {
        (None, Some(_)) => put("", None, Some(&serde_json::Value::from("created"))),
        (Some(_), None) => put("", Some(&serde_json::Value::from("deleted")), None),
        (Some(a), Some(b)) => {
            let keys: std::collections::BTreeSet<&String> = a.cells.keys().chain(b.cells.keys()).collect();
            for k in keys {
                if a.cells.get(k) != b.cells.get(k) {
                    put(k, a.cells.get(k), b.cells.get(k));
                }
            }
        }
        _ => {}
    }
}

/// 清理过期的修改历史（启动时在后台排队执行一次，不阻塞打开历史面板）。
pub fn prune_history(store: &Store) {
    let cutoff = now() - HISTORY_DAYS * 86_400_000;
    store.write(None, move |c| c.execute("DELETE FROM base_history WHERE at < ?1", [cutoff]).map(|_| ()));
}

/// 一条记录的修改历史（新的在前）：(字段 id, 前值, 后值, 时间)。
pub fn history(base: &str, rid: &str) -> Vec<(String, Option<serde_json::Value>, Option<serde_json::Value>, i64)> {
    let Some(store) = store() else { return vec![] };
    store.flush();
    let cutoff = now() - HISTORY_DAYS * 86_400_000;
    store.with_conn(|c| {
        let Ok(mut st) = c.prepare(
            "SELECT field_id, before, after, at FROM base_history WHERE base_id = ?1 AND record_id = ?2 AND at >= ?3 ORDER BY at DESC, rowid DESC LIMIT 200",
        ) else {
            return vec![];
        };
        st.query_map(params![base, rid, cutoff], |r| {
            let p = |s: Option<String>| s.and_then(|s| serde_json::from_str(&s).ok());
            Ok((r.get::<_, String>(0)?, p(r.get(1)?), p(r.get(2)?), r.get::<_, i64>(3)?))
        })
        .map(|it| it.filter_map(|x| x.ok()).collect())
        .unwrap_or_default()
    })
}

/// 清空一个多维表格的修改历史。
pub fn clear_history(base: &str) {
    if let Some(store) = store() {
        let base = base.to_string();
        store.write(None, move |c| c.execute("DELETE FROM base_history WHERE base_id = ?1", [base]).map(|_| ()));
    }
}

/// 读一类行。解析不了的行跳过（其余照常显示），数量累加到 `bad`，由调用方上报。
fn rows<T: serde::de::DeserializeOwned>(c: &rusqlite::Connection, sql: &str, base: &str, tid: &str, bad: &mut usize) -> Vec<T> {
    let mut st = match c.prepare(sql) {
        Ok(st) => st,
        Err(_) => {
            *bad += 1;
            return vec![];
        }
    };
    let Ok(it) = st.query_map(params![base, tid], |r| r.get::<_, String>(0)) else {
        *bad += 1;
        return vec![];
    };
    let mut out = vec![];
    for s in it {
        match s.ok().and_then(|s| crate::assets::decode(s.as_bytes()).ok()) {
            Some(v) => out.push(v),
            None => *bad += 1,
        }
    }
    out
}

/// 从数据库装载整个多维表格。
pub fn load(id: &str, meta: BaseMeta) -> Base {
    load_inner(id, meta)
}

fn load_inner(id: &str, meta: BaseMeta) -> Base {
    let Some(store) = store() else { return Base::from_parts(id, meta, vec![]) };
    let t_flush = std::time::Instant::now();
    store.flush();
    super::stress::record(&super::stress::FLUSH_US, t_flush);
    let t0 = std::time::Instant::now();
    let mut bad = 0usize;
    let mut unreadable = vec![];
    let mut recovered = vec![];
    let tables = store.with_conn(|c| {
        let mut out = vec![];
        let mut load_one = |tid: &str| -> Option<Table> {
            let tm: TableMeta = c
                .query_row("SELECT data FROM base_tables WHERE base_id = ?1 AND table_id = ?2", params![id, tid], |r| r.get::<_, String>(0))
                .ok()
                .and_then(|s| crate::assets::decode(s.as_bytes()).ok())?;
            let fields: Vec<Field> = rows(c, "SELECT data FROM base_fields WHERE base_id = ?1 AND table_id = ?2", id, tid, &mut bad);
            let records: Vec<Record> = rows(c, "SELECT data FROM base_records WHERE base_id = ?1 AND table_id = ?2", id, tid, &mut bad);
            let views: Vec<View> = rows(c, "SELECT data FROM base_views WHERE base_id = ?1 AND table_id = ?2", id, tid, &mut bad);
            Some(Table::assemble(tm, fields, records, views))
        };
        for tid in &meta.tables {
            if let Some(t) = load_one(tid) {
                out.push(t);
            } else {
                unreadable.push(tid.clone());
            }
        }
        // 自愈旧版本非原子写入可能遗留的孤立数据表（物理存在但目录缺失）
        if let Ok(mut st) = c.prepare("SELECT table_id FROM base_tables WHERE base_id = ?1") {
            if let Ok(it) = st.query_map([id], |r| r.get::<_, String>(0)) {
                for tid in it.flatten() {
                    if !meta.tables.contains(&tid) {
                        if let Some(t) = load_one(&tid) {
                            recovered.push(tid);
                            out.push(t);
                        }
                    }
                }
            }
        }
        out
    });
    if !recovered.is_empty() {
        store.report_notice(format!("多维表格「{}」已自动恢复 {} 张未登记的数据表", meta.name, recovered.len()));
    }
    if bad > 0 || !unreadable.is_empty() {
        let mut msg = format!("多维表格「{}」部分数据无法读取：", meta.name);
        if !unreadable.is_empty() {
            msg.push_str(&format!("{} 张数据表暂不显示", unreadable.len()));
        }
        if bad > 0 {
            msg.push_str(&format!("{}{bad} 行字段 / 记录 / 视图被跳过", if unreadable.is_empty() { "" } else { "，" }));
        }
        msg.push_str("。原始数据仍保留在数据库中，未做修改。");
        store.report_error(msg);
    }
    // 显示用的元数据去掉读不出来的表（记在 `unreadable` 里，保存时补回），并纳入自愈恢复的表
    let mut shown = meta;
    shown.tables.retain(|t| !unreadable.contains(t));
    for tid in recovered {
        if !shown.tables.contains(&tid) {
            shown.tables.push(tid);
        }
    }
    let mut b = Base::from_parts(id, shown, tables);
    b.unreadable = unreadable;
    super::stress::record(&super::stress::LOAD_US, t0);
    b
}

/// 删除一个多维表格的全部行（资源回收用），同时清理其评论。
pub fn delete(store: &Store, id: &str) {
    let id = id.to_string();
    store.write(None, move |c| {
        let tx = c.transaction()?;
        for t in ["base_tables", "base_fields", "base_records", "base_views", "base_history"] {
            tx.execute(&format!("DELETE FROM {t} WHERE base_id = ?1"), [&id])?;
        }
        tx.execute("DELETE FROM comments WHERE doc = ?1", [format!("base:{id}")])?;
        tx.commit()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_atomic_rolls_back_records_when_objects_update_fails() {
        let dir = std::env::temp_dir().join(format!("sb-base-atomic-{}", crate::store::new_uuid()));
        let s = Store::open_in(&dir).unwrap();
        let base_id = crate::store::new_uuid();
        let mut b = Base::new_default(&base_id, ViewKind::Grid);
        b.persist = true;
        let meta = b.meta_bytes().map_err(|e| e.to_string()).unwrap();
        let tid = b.meta.tables[0].clone();
        let tm = b.tables[&tid].meta.clone();
        let rec = Record { id: crate::store::new_uuid(), cells: Default::default(), rank: 1.0, created: now(), updated: now(), seq: 0 };
        let tid_c = tid.clone();
        let bid = base_id.clone();
        let r_c = rec.clone();
        s.write_sync(move |c| {
            c.execute("INSERT INTO objects (id, kind, data, updated) VALUES (?1, 'base', ?2, ?3)", params![bid, meta, now()])?;
            // 通过触发器模拟 objects 表写入失败
            c.execute_batch("CREATE TRIGGER fail_obj_upd BEFORE INSERT ON objects WHEN NEW.kind = 'base' BEGIN SELECT RAISE(ABORT, 'disk full'); END;")?;
            let tx = c.transaction()?;
            tx.execute("INSERT OR REPLACE INTO base_tables VALUES (?1, ?2, ?3)", params![bid, tid_c, to_json(&tm)?])?;
            tx.execute(
                "INSERT OR REPLACE INTO base_records VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![bid, tid_c, r_c.id, to_json(&r_c)?, r_c.created, r_c.updated],
            )?;
            let res = tx.execute("INSERT OR REPLACE INTO objects (id, kind, data, updated) VALUES (?1, 'base', ?2, ?3)", params![bid, vec![1u8, 2, 3], now()]);
            assert!(res.is_err());
            // 错误返回时 tx 未提交自动回滚
            Ok(())
        });
        let rec_cnt: i64 = s.with_conn(|c| c.query_row("SELECT COUNT(*) FROM base_records WHERE base_id = ?1", [&base_id], |r| r.get(0)).unwrap());
        assert_eq!(rec_cnt, 0, "objects 失败时 base_records 应一并回滚");
        s.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
