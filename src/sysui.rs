//! 不依赖 GPUI 窗口的系统级提示：系统通知、启动失败时的原生对话框。
//!
//! 通过 `osascript` 实现。所有拼进 AppleScript 字符串字面量的文本都必须经过 `quote`，
//! 否则内容里的 `\` 或 `"` 会让脚本语法错误（或被注入额外语句）。

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NOTIFY_IN_FLIGHT: AtomicUsize = AtomicUsize::new(0);
const MAX_NOTIFY_THREADS: usize = 4;

/// 转成 AppleScript 字符串字面量（含两侧引号）。
pub fn quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            // AppleScript 字符串支持 \n 转义；保持脚本本身是单行
            '\n' => out.push_str("\\n"),
            '\r' => {}
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 发一条 macOS 系统通知（后台线程执行，不阻塞调用方；限制最大并发线程数防止通知风暴）。脚本测试模式下不发。
pub fn notify(title: &str, body: &str) {
    if cfg!(feature = "dev") && std::env::var_os("STONEBROOK_SCRIPT").is_some() {
        return;
    }
    let cur = NOTIFY_IN_FLIGHT.load(Ordering::Relaxed);
    if cur >= MAX_NOTIFY_THREADS || NOTIFY_IN_FLIGHT.compare_exchange(cur, cur + 1, Ordering::AcqRel, Ordering::Relaxed).is_err() {
        return;
    }
    let script = format!("display notification {} with title {}", quote(body), quote(title));
    std::thread::spawn(move || {
        Command::new("/usr/bin/osascript").arg("-e").arg(script).output().ok();
        NOTIFY_IN_FLIGHT.fetch_sub(1, Ordering::Release);
    });
}

/// 关闭窗口前的异步保存失败确认对话框（返回 true 表示允许关闭）。
pub fn confirm_dialog(title: &str, message: &str, ok_btn: &str, cancel_btn: &str) -> bool {
    if cfg!(feature = "dev") && std::env::var_os("STONEBROOK_SCRIPT").is_some() {
        return true;
    }
    let script = format!(
        "display alert {} message {} as warning buttons {{{}, {}}} default button {}",
        quote(title),
        quote(message),
        quote(cancel_btn),
        quote(ok_btn),
        quote(cancel_btn)
    );
    Command::new("/usr/bin/osascript").arg("-e").arg(script).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(ok_btn))
}

/// 启动阶段的致命错误：弹原生对话框（此时还没有窗口），可选「打开数据目录」。阻塞直到用户关闭。
pub fn fatal_dialog(title: &str, message: &str, data_dir: &std::path::Path) {
    let script =
        format!("display alert {} message {} as critical buttons {{\"打开数据目录\", \"退出\"}} default button \"退出\"", quote(title), quote(message));
    let out = Command::new("/usr/bin/osascript").arg("-e").arg(script).output();
    if let Ok(o) = out {
        if String::from_utf8_lossy(&o.stdout).contains("打开数据目录") {
            Command::new("/usr/bin/open").arg("--").arg(data_dir).spawn().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quote_escapes_backslash_and_quote() {
        assert_eq!(quote(r#"a"b\"#), r#""a\"b\\""#);
        assert_eq!(quote("x\ny"), "\"x\\ny\"");
    }
}
