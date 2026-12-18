//! 完整备份 / 恢复：把数据库与 assets 目录打成一个 zip，换机器或出问题时可整体还原。
//!
//! 包内容：`manifest.json`（格式版本、库版本）、`easylark.db`（`VACUUM INTO` 的一致快照）、`assets/**`。
//! 数据里的资源都是相对引用（见 `assets`），换目录 / 换机器恢复不需要改写路径。
//! 恢复分两步，避免在运行中替换正在使用的数据库：
//! 1. `stage_restore`：校验并解压到数据目录下的 `restore-pending/`；
//! 2. 下次启动时 `apply_pending`（先于 `Store::open`）：当前的库与 assets 移到 `recovery/pre-restore-<时间>/`（不删除），
//!    换入备份内容。

use crate::store::{data_dir, new_uuid, now_ms, write_atomic, DB_FILE};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// 2：资源改为相对引用，不再记录 assets 绝对路径
const FORMAT: u32 = 2;
const PENDING: &str = "restore-pending";
const READY_MARKER: &str = ".ready";
const JOURNAL_FILE: &str = "restore-journal.json";

/// 解压炸弹防护上限
const MAX_ZIP_ENTRIES: usize = 100_000;
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct PendingRestore {
    pub app_version: String,
}

#[derive(Debug)]
pub enum ApplyResult {
    Ok {
        message: String,
        old_dir: PathBuf,
    },
    /// 正常恢复失败且已完整回滚，活动目录未改动
    Failed(String),
    /// 移出/移入或回滚阶段中途失败，可能处于部分恢复状态，不能直接建空库
    Partial(String),
}

#[derive(Serialize, Deserialize)]
struct RestoreJournal {
    old_dir: PathBuf,
    phase: String,
}

#[derive(Serialize, Deserialize)]
struct Manifest {
    format: u32,
    /// 导出时数据库的 schema 版本（`PRAGMA user_version`）
    schema: usize,
    created_ms: i64,
    app_version: String,
}

pub struct ExportStats {
    pub files: usize,
    pub bytes: u64,
}

fn zip_err(e: zip::result::ZipError) -> anyhow::Error {
    anyhow!("{e}")
}

/// 已压缩过的格式直接存储，省 CPU。
fn stored(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "mp3" | "mp4" | "m4a" | "mov" | "zip" | "pdf" | "aac" | "ogg")
}

fn add_dir(zw: &mut ZipWriter<File>, root: &Path, dir: &Path, stats: &mut ExportStats) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let ft = entry.file_type()?;
        if ft.is_dir() {
            add_dir(zw, root, &path, stats)?;
        } else if ft.is_file() {
            let rel = path.strip_prefix(root)?.to_string_lossy().replace('\\', "/");
            let method = if stored(&path) { CompressionMethod::Stored } else { CompressionMethod::Deflated };
            zw.start_file(format!("assets/{rel}"), SimpleFileOptions::default().compression_method(method).large_file(true)).map_err(zip_err)?;
            stats.bytes += io::copy(&mut File::open(&path)?, zw)?;
            stats.files += 1;
        }
    }
    Ok(())
}

/// 导出完整备份到 `dest`。调用前须已把内存里的修改落盘（`objects::flush_dirty(true)`）。可在后台线程执行。
pub fn export(store: &crate::store::Store, dest: &Path) -> Result<ExportStats> {
    if !store.flush() {
        bail!("等待未保存数据落盘超时，已取消备份");
    }
    let dest_parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(dest_parent)?;
    if let (Ok(canon_data), Ok(canon_parent)) = (store.data_dir.canonicalize(), dest_parent.canonicalize()) {
        if canon_parent.starts_with(&canon_data) {
            bail!("备份目标路径不能放在应用数据目录内部");
        }
    }
    let tmp_db = data_dir().join(format!("backup-snapshot-{}.db", new_uuid()));
    let _ = fs::remove_file(&tmp_db);
    // 独立连接执行：不占用界面线程的读连接（大库 VACUUM 期间界面不卡）
    store.snapshot_to(&tmp_db).context("生成数据库快照失败")?;

    let dest_name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("backup.zip");
    let tmp_zip = dest_parent.join(format!(".{dest_name}.tmp.{}", new_uuid()));
    let result = (|| -> Result<ExportStats> {
        let assets = store.assets_dir();
        let mut zw = ZipWriter::new(File::create(&tmp_zip)?);
        let mut stats = ExportStats { files: 0, bytes: 0 };
        let manifest =
            Manifest { format: FORMAT, schema: crate::store::schema_version(), created_ms: now_ms(), app_version: env!("CARGO_PKG_VERSION").to_string() };
        zw.start_file("manifest.json", SimpleFileOptions::default()).map_err(zip_err)?;
        zw.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
        zw.start_file(DB_FILE, SimpleFileOptions::default().compression_method(CompressionMethod::Deflated).large_file(true)).map_err(zip_err)?;
        stats.bytes += io::copy(&mut File::open(&tmp_db)?, &mut zw)?;
        stats.files += 1;
        if assets.is_dir() {
            add_dir(&mut zw, &assets, &assets, &mut stats)?;
        }
        let file = zw.finish().map_err(zip_err)?;
        file.sync_all()?;
        fs::rename(&tmp_zip, dest)?;
        Ok(stats)
    })();
    let _ = fs::remove_file(&tmp_db);
    if result.is_err() {
        let _ = fs::remove_file(&tmp_zip);
    }
    result
}

/// 清除备份数据库里与当前设备强绑定的更新器状态，防止恶意备份串联更新器越权安装。
fn strip_machine_local_kv(db_path: &Path) -> Result<()> {
    let conn = rusqlite::Connection::open(db_path)?;
    let has_kv: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='kv')", [], |r| r.get(0))?;
    if has_kv {
        conn.execute(
            "DELETE FROM kv WHERE k IN ('pending_update', 'auto_install_update', 'skipped_version', 'update_checked', 'update_retry_at', 'update_failures')",
            [],
        )?;
    }
    drop(conn);
    for suf in ["-wal", "-shm"] {
        let _ = fs::remove_file(format!("{}{suf}", db_path.display()));
    }
    Ok(())
}

/// 校验备份并解压到唯一暂存目录后再原子替换到 `restore-pending`；下次启动生效。可在后台线程执行。
pub fn stage_restore(zip_path: &Path) -> Result<()> {
    let mut ar = ZipArchive::new(File::open(zip_path)?).map_err(|_| anyhow!("不是有效的轻雀备份文件"))?;
    if ar.len() > MAX_ZIP_ENTRIES {
        bail!("备份条目过多（{} > {}），已拒绝", ar.len(), MAX_ZIP_ENTRIES);
    }
    let manifest: Manifest = {
        let f = ar.by_name("manifest.json").map_err(|_| anyhow!("不是轻雀备份文件（缺少 manifest.json）"))?;
        let mut buf = Vec::new();
        f.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > MAX_MANIFEST_BYTES {
            bail!("备份 manifest.json 超过大小限制");
        }
        serde_json::from_slice(&buf).map_err(|_| anyhow!("备份信息损坏"))?
    };
    if manifest.format != FORMAT {
        bail!("备份格式版本 {} 不受支持", manifest.format);
    }
    if manifest.schema > crate::store::schema_version() {
        bail!("备份来自更新版本的轻雀（库版本 {} > {}），请先升级应用", manifest.schema, crate::store::schema_version());
    }
    if ar.by_name(DB_FILE).is_err() {
        bail!("备份里没有数据库");
    }

    let dir = data_dir();
    let staging = dir.join(format!("restore-staging-{}", new_uuid()));
    fs::create_dir_all(&staging)?;
    let res = (|| -> Result<()> {
        let mut total_bytes: u64 = 0;
        for i in 0..ar.len() {
            let f = ar.by_index(i).map_err(zip_err)?;
            if f.is_symlink() {
                bail!("备份包含不安全的符号链接：{}", f.name());
            }
            // enclosed_name 拒绝 `..` 与绝对路径，防止解压逃出目录
            let Some(rel) = f.enclosed_name() else { bail!("备份含非法路径：{}", f.name()) };
            let out = staging.join(rel);
            if f.is_dir() {
                fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(p) = out.parent() {
                fs::create_dir_all(p)?;
            }
            let mut limited = f.take(MAX_ENTRY_BYTES + 1);
            let mut out_f = File::create(&out)?;
            let n = io::copy(&mut limited, &mut out_f)?;
            if n > MAX_ENTRY_BYTES {
                bail!("备份中单文件超过大小上限（> 2 GiB）");
            }
            total_bytes = total_bytes.saturating_add(n);
            if total_bytes > MAX_TOTAL_BYTES {
                bail!("备份总解压体积超过上限（> 8 GiB）");
            }
        }
        let staged_db = staging.join(DB_FILE);
        if !staged_db.is_file() {
            bail!("备份里缺少数据库文件");
        }
        {
            let c = rusqlite::Connection::open_with_flags(&staged_db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
            if ok != "ok" {
                bail!("备份中的数据库已损坏：{ok}");
            }
            let user_ver: usize = c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))? as usize;
            if user_ver > crate::store::schema_version() || user_ver != manifest.schema {
                bail!("备份库版本号异常（{}，声明 {}）", user_ver, manifest.schema);
            }
            let has_docs: bool = c.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='docs')", [], |r| r.get(0))?;
            if !has_docs {
                bail!("备份中的数据库缺少文档表");
            }
        }
        strip_machine_local_kv(&staged_db)?;
        write_atomic(&staging.join(READY_MARKER), b"ready")?;
        Ok(())
    })();
    if let Err(e) = res {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }

    let pending = dir.join(PENDING);
    let old_pending = dir.join(format!("restore-pending-old-{}", new_uuid()));
    let had_old = if pending.exists() {
        fs::rename(&pending, &old_pending)?;
        true
    } else {
        false
    };
    if let Err(e) = fs::rename(&staging, &pending) {
        if had_old {
            let _ = fs::rename(&old_pending, &pending);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(e.into());
    }
    if had_old {
        let _ = fs::remove_dir_all(&old_pending);
    }
    Ok(())
}

/// 查询是否有已完成校验、等待下次启动应用的待恢复备份。
pub fn pending_restore_info() -> Option<PendingRestore> {
    let pending = data_dir().join(PENDING);
    if !pending.join(READY_MARKER).is_file() {
        return None;
    }
    let m: Manifest = serde_json::from_slice(&fs::read(pending.join("manifest.json")).ok()?).ok()?;
    if m.format != FORMAT || m.schema > crate::store::schema_version() {
        return None;
    }
    Some(PendingRestore { app_version: m.app_version })
}

/// 取消尚未执行的待恢复备份。
pub fn cancel_restore() -> Result<()> {
    let pending = data_dir().join(PENDING);
    if pending.exists() {
        fs::remove_dir_all(&pending)?;
    }
    Ok(())
}

fn active_items() -> Vec<String> {
    vec![DB_FILE.into(), format!("{DB_FILE}-wal"), format!("{DB_FILE}-shm"), "assets".into()]
}

fn restore_items_from_dir(src: &Path, dst: &Path, remove_existing: bool) -> Result<()> {
    for name in active_items() {
        let s = src.join(&name);
        if !s.exists() {
            continue;
        }
        let d = dst.join(&name);
        if remove_existing && d.exists() {
            if d.is_dir() {
                fs::remove_dir_all(&d)?;
            } else {
                fs::remove_file(&d)?;
            }
        }
        if !d.exists() {
            fs::rename(&s, &d)?;
        }
    }
    Ok(())
}

/// 把之前 `apply_pending` 移出的旧数据放回数据目录（恢复后开库失败时使用）。
pub fn rollback_restore(old_dir: &Path) -> Result<()> {
    let dir = data_dir();
    restore_items_from_dir(old_dir, &dir, true)
}

/// 启动时（打开数据库之前）调用：若有待恢复的备份，就换入。
pub fn apply_pending() -> Option<ApplyResult> {
    let dir = data_dir();
    let pending = dir.join(PENDING);
    if !pending.exists() {
        return None;
    }
    if let Ok(raw) = fs::read(pending.join(JOURNAL_FILE)) {
        if let Ok(journal) = serde_json::from_slice::<RestoreJournal>(&raw) {
            if journal.phase != "done" {
                let rollback_res = restore_items_from_dir(&journal.old_dir, &dir, true);
                let failed = dir.join(format!("restore-failed-{}-{}", now_ms(), new_uuid()));
                let _ = fs::rename(&pending, &failed);
                return Some(match rollback_res {
                    Ok(()) => ApplyResult::Failed(format!("上次恢复曾意外中断，已尝试恢复原数据，备份目录移至 {}", failed.display())),
                    Err(e) => ApplyResult::Partial(format!(
                        "上次恢复意外中断且回滚原数据失败：{e:#}。原数据备份位于 {}，请手动检查后再启动",
                        journal.old_dir.display()
                    )),
                });
            } else {
                let _ = fs::remove_file(pending.join(READY_MARKER));
                let _ = fs::remove_file(pending.join(JOURNAL_FILE));
                let _ = fs::remove_dir_all(&pending);
                return None;
            }
        }
    }
    if !pending.join(READY_MARKER).is_file() {
        let failed = dir.join(format!("restore-failed-{}-{}", now_ms(), new_uuid()));
        let kept = fs::rename(&pending, &failed).map(|_| format!("，未完成目录已移到 {}", failed.display())).unwrap_or_default();
        return Some(ApplyResult::Failed(format!("待恢复备份尚未完成校验或写入{kept}。当前数据未改动")));
    }
    let manifest_res = fs::read(pending.join("manifest.json"))
        .map_err(|e| anyhow!("读取备份信息失败：{e}"))
        .and_then(|b| serde_json::from_slice::<Manifest>(&b).map_err(|e| anyhow!("备份信息损坏：{e}")))
        .and_then(|m| {
            if m.format != FORMAT {
                bail!("备份格式版本 {} 不受支持", m.format);
            }
            if m.schema > crate::store::schema_version() {
                bail!("备份来自更新版本（库版本 {} > {}）", m.schema, crate::store::schema_version());
            }
            if !pending.join(DB_FILE).is_file() {
                bail!("待恢复目录缺少数据库文件");
            }
            Ok(())
        });
    if let Err(e) = manifest_res {
        let failed = dir.join(format!("restore-failed-{}-{}", now_ms(), new_uuid()));
        let kept = fs::rename(&pending, &failed).map(|_| format!("，备份内容已移到 {}", failed.display())).unwrap_or_default();
        return Some(ApplyResult::Failed(format!("从备份恢复失败：{e:#}{kept}。当前数据未改动")));
    }

    match swap_in(&dir, &pending) {
        Ok((old_dir, warn)) => {
            let warn = warn.map(|w| format!("（警告：{w}）")).unwrap_or_default();
            Some(ApplyResult::Ok { message: format!("已从备份恢复，原数据保留在 {}{warn}", old_dir.display()), old_dir })
        }
        Err((e, partial_old)) => {
            let failed = dir.join(format!("restore-failed-{}-{}", now_ms(), new_uuid()));
            let kept = fs::rename(&pending, &failed).map(|_| format!("，备份内容已移到 {}", failed.display())).unwrap_or_default();
            Some(match partial_old {
                Some(old_path) => ApplyResult::Partial(format!(
                    "从备份恢复失败且未能完整回滚：{e:#}{kept}。当前数据可能处于部分恢复状态，原数据保留在 {}",
                    old_path.display()
                )),
                None => ApplyResult::Failed(format!("从备份恢复失败：{e:#}{kept}。当前数据未改动")),
            })
        }
    }
}

/// 换入备份。返回 (旧数据目录, 可选清理警告)；失败时返回 (错误, 若回滚未完全成功则附带 old_dir)。
fn swap_in(dir: &Path, pending: &Path) -> std::result::Result<(PathBuf, Option<String>), (anyhow::Error, Option<PathBuf>)> {
    let old = dir.join("recovery").join(format!("pre-restore-{}-{}", now_ms(), new_uuid()));
    if let Err(e) = fs::create_dir_all(&old) {
        return Err((e.into(), None));
    }
    let journal_path = pending.join(JOURNAL_FILE);
    let write_journal = |phase: &str| -> Result<()> {
        let j = RestoreJournal { old_dir: old.clone(), phase: phase.to_string() };
        write_atomic(&journal_path, serde_json::to_string(&j)?.as_bytes()).map_err(Into::into)
    };
    if let Err(e) = write_journal("moving_out") {
        return Err((e, None));
    }

    let mut moved_out: Vec<String> = Vec::new();
    for name in active_items() {
        let p = dir.join(&name);
        if p.exists() {
            if let Err(e) = fs::rename(&p, old.join(&name)) {
                let mut rb_err = None;
                for m in moved_out.into_iter().rev() {
                    if let Err(re) = fs::rename(old.join(&m), dir.join(&m)) {
                        rb_err = Some(re);
                    }
                }
                let _ = fs::remove_file(&journal_path);
                return if let Some(re) = rb_err {
                    Err((anyhow!("移出旧数据失败（{e}），且回滚失败（{re}）"), Some(old)))
                } else {
                    Err((anyhow!("移出旧数据失败：{e}"), None))
                };
            }
            moved_out.push(name);
        }
    }

    if let Err(e) = write_journal("moving_in") {
        let mut rb_err = None;
        for m in moved_out.into_iter().rev() {
            if let Err(re) = fs::rename(old.join(&m), dir.join(&m)) {
                rb_err = Some(re);
            }
        }
        return if let Some(re) = rb_err { Err((anyhow!("记录恢复日志失败（{e}），且回滚失败（{re}）"), Some(old))) } else { Err((e, None)) };
    }

    let mut moved_in: Vec<String> = Vec::new();
    let move_in_res = (|| -> Result<()> {
        fs::rename(pending.join(DB_FILE), dir.join(DB_FILE))?;
        moved_in.push(DB_FILE.into());
        if pending.join("assets").is_dir() {
            fs::rename(pending.join("assets"), dir.join("assets"))?;
            moved_in.push("assets".into());
        } else {
            fs::create_dir_all(dir.join("assets"))?;
            moved_in.push("assets".into());
        }
        Ok(())
    })();

    if let Err(e) = move_in_res {
        let mut rb_errs: Vec<String> = Vec::new();
        for m in moved_in.into_iter().rev() {
            let cur = dir.join(&m);
            if !cur.exists() {
                continue;
            }
            let back = pending.join(&m);
            if back.exists() {
                if cur.is_dir() {
                    if let Err(re) = fs::remove_dir_all(&cur) {
                        rb_errs.push(format!("{m}: {re}"));
                    }
                } else if let Err(re) = fs::remove_file(&cur) {
                    rb_errs.push(format!("{m}: {re}"));
                }
            } else if let Err(re) = fs::rename(&cur, &back) {
                rb_errs.push(format!("{m}: {re}"));
            }
        }
        for m in moved_out.into_iter().rev() {
            let src = old.join(&m);
            let dst = dir.join(&m);
            if src.exists() && !dst.exists() {
                if let Err(re) = fs::rename(&src, &dst) {
                    rb_errs.push(format!("恢复旧 {m}: {re}"));
                }
            }
        }
        if rb_errs.is_empty() {
            let _ = fs::remove_file(&journal_path);
            return Err((e, None));
        }
        return Err((anyhow!("换入备份失败（{e}），回滚遇到错误：{}", rb_errs.join("; ")), Some(old)));
    }

    let _ = write_journal("done");
    let _ = fs::remove_file(pending.join(READY_MARKER));
    let _ = fs::remove_file(&journal_path);
    let warn = if let Err(e) = fs::remove_dir_all(pending) {
        let aside = dir.join(format!("restore-cleanup-{}-{}", now_ms(), new_uuid()));
        if fs::rename(pending, &aside).is_err() {
            Some(format!("暂存目录未能清理（{e}），请手动删除 {}", pending.display()))
        } else {
            None
        }
    } else {
        None
    };
    Ok((old, warn))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 导出 → 暂存 → 换入，且 assets 路径变化时文档里的旧路径被改写；旧数据保留在 recovery/。
    #[test]
    fn export_stage_apply_roundtrip() {
        let _env = crate::store::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("stonebrook-rt-{}", crate::store::new_uuid()));
        let src = root.join("src");
        let dst = root.join("dst");
        fs::create_dir_all(&dst).unwrap();
        std::env::set_var(crate::store::DATA_DIR_ENV, &src);
        let store = crate::store::Store::open().unwrap();
        use crate::model::{Block, BlockKind, DocContent, RichText};
        let pic = store.assets_dir().join("pic.png").to_string_lossy().to_string();
        let id = store.create(None, &DocContent::from_blocks(vec![Block::new(BlockKind::image(pic), RichText::default())]));
        fs::write(store.assets_dir().join("pic.png"), b"png-bytes").unwrap();
        let zip = root.join("b.zip");
        let st = export(&store, &zip).unwrap();
        assert_eq!(st.files, 2);

        // 在另一个数据目录里先放一份「旧数据」，再恢复
        std::env::set_var(crate::store::DATA_DIR_ENV, &dst);
        fs::create_dir_all(dst.join("assets")).unwrap();
        fs::write(dst.join(DB_FILE), b"old").unwrap();
        stage_restore(&zip).unwrap();
        assert!(pending_restore_info().is_some());
        assert!(matches!(apply_pending(), Some(ApplyResult::Ok { .. })));
        assert_eq!(fs::read(dst.join("assets/pic.png")).unwrap(), b"png-bytes");
        // 落盘的是相对引用；换了数据目录后读出来自动指向新位置
        let c = rusqlite::Connection::open(dst.join(DB_FILE)).unwrap();
        let raw: String = c.query_row("SELECT content FROM docs WHERE id = ?1", [&id], |r| r.get(0)).unwrap();
        assert!(raw.contains("stonebrook://asset/pic.png") && !raw.contains(&src.to_string_lossy().to_string()), "{raw}");
        let doc = DocContent::try_from_json(&raw).unwrap();
        let BlockKind::Image { path, .. } = &doc.blocks[1].kind else { panic!() };
        assert_eq!(path, &dst.join("assets/pic.png").to_string_lossy().to_string());
        let pre: Vec<_> = fs::read_dir(dst.join("recovery")).unwrap().flatten().collect();
        assert_eq!(pre.len(), 1);
        assert_eq!(fs::read(pre[0].path().join(DB_FILE)).unwrap(), b"old");
        assert!(!dst.join(PENDING).exists());
        std::env::remove_var(crate::store::DATA_DIR_ENV);
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn stage_strips_updater_kv_and_apply_rejects_incomplete_pending() {
        let _env = crate::store::TEST_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("stonebrook-bk-sec-{}", crate::store::new_uuid()));
        let src = root.join("src");
        let dst = root.join("dst");
        fs::create_dir_all(&dst).unwrap();
        std::env::set_var(crate::store::DATA_DIR_ENV, &src);
        let store = crate::store::Store::open().unwrap();
        store.set_kv("pending_update", r#"[{"version":"9.9.9"},"/tmp/evil.app"]"#);
        store.set_kv("auto_install_update", "1");
        store.set_kv("keep_me", "yes");
        store.flush();
        let zip = root.join("b.zip");
        export(&store, &zip).unwrap();

        // 不完整暂存（缺少 .ready）必须被拒绝且不动原数据
        std::env::set_var(crate::store::DATA_DIR_ENV, &dst);
        fs::write(dst.join(DB_FILE), b"untouched").unwrap();
        fs::create_dir_all(dst.join(PENDING)).unwrap();
        fs::write(dst.join(PENDING).join("manifest.json"), b"{}").unwrap();
        assert!(matches!(apply_pending(), Some(ApplyResult::Failed(_))));
        assert_eq!(fs::read(dst.join(DB_FILE)).unwrap(), b"untouched");

        // 合法备份换入后更新器本机状态 KV 必须被剥离
        stage_restore(&zip).unwrap();
        assert!(matches!(apply_pending(), Some(ApplyResult::Ok { .. })));
        let c = rusqlite::Connection::open(dst.join(DB_FILE)).unwrap();
        let upd: Option<String> = c.query_row("SELECT v FROM kv WHERE k = 'pending_update'", [], |r| r.get(0)).ok();
        assert!(upd.is_none());
        let keep: String = c.query_row("SELECT v FROM kv WHERE k = 'keep_me'", [], |r| r.get(0)).unwrap();
        assert_eq!(keep, "yes");

        // 测试 export 失败不会抹掉已有 dest 文件
        let existing = root.join("existing.zip");
        fs::write(&existing, b"good-backup").unwrap();
        let bad_dest = store.assets_dir().join("inside.zip");
        assert!(export(&store, &bad_dest).is_err());
        assert_eq!(fs::read(&existing).unwrap(), b"good-backup");

        // 模拟 swap_in 换入阶段失败（待恢复目录缺少数据库）：旧库和 assets 必须完整回滚不丢失
        fs::create_dir_all(dst.join("assets")).unwrap();
        fs::write(dst.join("assets/keep.txt"), b"keep-asset").unwrap();
        let pending = dst.join(PENDING);
        fs::create_dir_all(&pending).unwrap();
        fs::write(pending.join("manifest.json"), b"{}").unwrap();
        let live_db_before = fs::read(dst.join(DB_FILE)).unwrap();
        assert!(swap_in(&dst, &pending).is_err());
        assert_eq!(fs::read(dst.join(DB_FILE)).unwrap(), live_db_before);
        assert_eq!(fs::read(dst.join("assets/keep.txt")).unwrap(), b"keep-asset");

        std::env::remove_var(crate::store::DATA_DIR_ENV);
        fs::remove_dir_all(root).ok();
    }
}
