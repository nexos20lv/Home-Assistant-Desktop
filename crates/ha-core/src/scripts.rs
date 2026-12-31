//! Safety checks for startup scripts.

pub const MAX_SCRIPTS: usize = 20;
const MAX_COMMAND_LEN: usize = 200;

/// Split the editor text into command lines (max 20, empty lines ignored).
pub fn parse_startup_scripts(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(MAX_SCRIPTS)
        .map(str::to_string)
        .collect()
}

/// Conservative check used when Safe Mode is on.
///
/// Blocks chained commands, destructive commands and commands that are too
/// long. It is a guard rail, not a sandbox: Safe Mode still asks the user
/// before running anything.
pub fn is_command_safe(command: &str) -> bool {
    let command = command.trim();
    if command.is_empty() || command.len() > MAX_COMMAND_LEN {
        return false;
    }
    if command.contains("&&") || command.contains("||") || command.contains(';') || command.contains('`') {
        return false;
    }
    let lower = command.to_ascii_lowercase();
    let blocked = [
        "rm -rf /",
        "rm -fr /",
        "mkfs",
        "shutdown",
        "reboot",
        "del /s",
        "dd if=",
        ":(){",
        "format c:",
    ];
    !blocked.iter().any(|pattern| lower.contains(pattern))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lines_and_applies_limits() {
        let text = "\n  echo hello \n\n wakeonlan AA:BB:CC:DD:EE:FF \n";
        assert_eq!(
            parse_startup_scripts(text),
            vec!["echo hello".to_string(), "wakeonlan AA:BB:CC:DD:EE:FF".to_string()]
        );
        let many = (1..=30).map(|i| format!("echo {i}")).collect::<Vec<_>>().join("\n");
        assert_eq!(parse_startup_scripts(&many).len(), MAX_SCRIPTS);
    }

    #[test]
    fn accepts_simple_commands() {
        assert!(is_command_safe("echo 'Ready to control'"));
        assert!(is_command_safe("wakeonlan AA:BB:CC:DD:EE:FF"));
        assert!(is_command_safe("python3 /home/user/scripts/sync.py"));
    }

    #[test]
    fn blocks_chained_and_destructive_commands() {
        assert!(!is_command_safe("echo a && rm -rf /"));
        assert!(!is_command_safe("echo a; reboot"));
        assert!(!is_command_safe("echo `whoami`"));
        assert!(!is_command_safe("sudo dd if=/dev/zero of=/dev/sda"));
        assert!(!is_command_safe("rm -rf /"));
        assert!(!is_command_safe("mkfs.ext4 /dev/sdb"));
        assert!(!is_command_safe("del /s C:\\"));
        assert!(!is_command_safe(&"a".repeat(201)));
        assert!(!is_command_safe("   "));
    }
}
