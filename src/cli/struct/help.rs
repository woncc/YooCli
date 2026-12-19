/// One argument or option in a command's help text.
///
/// All values are `&'static str`, so the table is resolved at compile time
/// with no runtime allocation.
pub(crate) struct ArgHelp {
    /// How the argument is written, e.g. `--json` or `<session-id>`.
    pub(crate) name: &'static str,
    /// One-line explanation shown next to the name.
    pub(crate) description: &'static str,
}

/// Help text for a single `yoocli cli` subcommand.
pub(crate) struct CommandHelp {
    /// Subcommand name as typed by the user, e.g. `exec`.
    pub(crate) name: &'static str,
    /// One-line summary used in the overview list.
    pub(crate) summary: &'static str,
    /// Full usage line, e.g. `yoocli cli exec <session-id> ...`.
    pub(crate) usage: &'static str,
    /// Arguments and options accepted by the command.
    pub(crate) args: &'static [ArgHelp],
    /// Example invocations.
    pub(crate) examples: &'static [&'static str],
}

/// The single source of truth for all command help.
///
/// The overview, the per-command lookup and the consistency tests all read
/// from this table, so adding a command here exposes it everywhere.
pub(crate) const COMMANDS: &[CommandHelp] = &[
    CommandHelp {
        name: "import",
        summary: "Import sessions from a YooCli export file",
        usage: "yoocli cli import <export.json> [--dry-run] [--json]",
        args: &[
            ArgHelp {
                name: "<export.json>",
                description: "Path to a YooCli export file",
            },
            ArgHelp {
                name: "--dry-run",
                description: "Preview the import without writing any sessions",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &[
            "yoocli cli import backup.json --dry-run",
            "yoocli cli import backup.json --json",
        ],
    },
    CommandHelp {
        name: "sessions",
        summary: "List saved sessions",
        usage: "yoocli cli sessions [--group <name>] [--json]",
        args: &[
            ArgHelp {
                name: "--group <name>",
                description: "Only list sessions in this group",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &[
            "yoocli cli sessions",
            "yoocli cli sessions --group prod --json",
        ],
    },
    CommandHelp {
        name: "session",
        summary: "Show details for a single saved session",
        usage: "yoocli cli session <session-id> [--json]",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &["yoocli cli session 3f9c1a --json"],
    },
    CommandHelp {
        name: "exec",
        summary: "Run a command on a remote session and print its output",
        usage: "yoocli cli exec <session-id> [--timeout <seconds>] [--cwd <dir>] [--env NAME=value]... [--stdin <text>] [--sudo] [--run-as <user>] [--json] -- <command>",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "--timeout <seconds>",
                description: "Give up after this many seconds (default 30)",
            },
            ArgHelp {
                name: "--cwd <dir>",
                description: "Run the command in this remote directory (exit 125 if it cannot be entered)",
            },
            ArgHelp {
                name: "--env NAME=value",
                description: "Set an environment variable for the command; repeat for more",
            },
            ArgHelp {
                name: "--stdin <text>",
                description: "Feed this text to the command's input, e.g. answers to prompts",
            },
            ArgHelp {
                name: "--sudo",
                description: "Run with sudo as root, using the session's saved password",
            },
            ArgHelp {
                name: "--run-as <user>",
                description: "Run as another account through sudo (implies --sudo)",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
            ArgHelp {
                name: "-- <command>",
                description: "Everything after '--' is sent to the remote shell",
            },
        ],
        examples: &[
            "yoocli cli exec 3f9c1a -- uptime",
            "yoocli cli exec 3f9c1a --timeout 60 -- ls -la /var/log",
            "yoocli cli exec 3f9c1a --sudo --cwd /etc/nginx -- nginx -t",
            "yoocli cli exec 3f9c1a --stdin \"y\" -- apt-get remove old-package",
        ],
    },
    CommandHelp {
        name: "audit",
        summary: "Show the audit log of CLI and MCP operations",
        usage: "yoocli cli audit [--host <host>] [--session <session-id>] [--tool <tool>] [--limit <n>] [--json]",
        args: &[
            ArgHelp {
                name: "--host <host>",
                description: "Only operations against this host",
            },
            ArgHelp {
                name: "--session <session-id>",
                description: "Only operations on this saved session",
            },
            ArgHelp {
                name: "--tool <tool>",
                description: "Only this tool, e.g. run_command",
            },
            ArgHelp {
                name: "--limit <n>",
                description: "Newest n records (default 50, at most 500)",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON, including the hash-chain check",
            },
        ],
        examples: &[
            "yoocli cli audit --host 192.168.100.41",
            "yoocli cli audit --tool run_command --limit 20 --json",
        ],
    },
    CommandHelp {
        name: "files",
        summary: "List the contents of a remote directory",
        usage: "yoocli cli files <session-id> [path] [--json]",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "[path]",
                description: "Remote directory to list (default '.')",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &[
            "yoocli cli files 3f9c1a",
            "yoocli cli files 3f9c1a /etc --json",
        ],
    },
    CommandHelp {
        name: "read",
        summary: "Read a remote text file and print its contents",
        usage: "yoocli cli read <session-id> <remote-path> [--json]",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "<remote-path>",
                description: "Path of the text file to read",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &["yoocli cli read 3f9c1a /etc/hostname"],
    },
    CommandHelp {
        name: "upload",
        summary: "Upload a local file to a remote directory",
        usage: "yoocli cli upload <session-id> <local-path> <remote-directory> [--json]",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "<local-path>",
                description: "Local file to upload",
            },
            ArgHelp {
                name: "<remote-directory>",
                description: "Remote directory to upload into",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &["yoocli cli upload 3f9c1a ./app.log /var/log"],
    },
    CommandHelp {
        name: "download",
        summary: "Download a remote file to a local directory",
        usage: "yoocli cli download <session-id> <remote-path> <local-directory> [--json]",
        args: &[
            ArgHelp {
                name: "<session-id>",
                description: "Session id as shown by 'yoocli cli sessions'",
            },
            ArgHelp {
                name: "<remote-path>",
                description: "Remote file to download",
            },
            ArgHelp {
                name: "<local-directory>",
                description: "Local directory to save the file into",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &["yoocli cli download 3f9c1a /var/log/app.log ./logs"],
    },
    // The help command describes itself so the table stays self-contained.
    CommandHelp {
        name: "help",
        summary: "Show help for a command",
        usage: "yoocli cli help [command] [--json]",
        args: &[
            ArgHelp {
                name: "[command]",
                description: "Command to describe; omit for an overview",
            },
            ArgHelp {
                name: "--json",
                description: "Print machine-readable JSON",
            },
        ],
        examples: &[
            "yoocli cli help",
            "yoocli cli help exec",
            "yoocli cli help --json",
        ],
    },
];

/// Look up a command's help by its name.
pub(crate) fn find(name: &str) -> Option<&'static CommandHelp> {
    // The table is tiny, so a linear scan beats building an index.
    COMMANDS.iter().find(|help| help.name == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command name appears exactly once and no two names collide.
    #[test]
    fn every_command_has_unique_help() {
        for name in [
            "import", "sessions", "session", "exec", "files", "read", "upload", "download", "help",
        ] {
            let matches = COMMANDS.iter().filter(|help| help.name == name).count();
            assert_eq!(matches, 1, "missing help for {name}");
        }

        let mut names: Vec<_> = COMMANDS.iter().map(|help| help.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), COMMANDS.len(), "help names must be unique");
    }

    #[test]
    fn resolves_known_and_unknown_names() {
        assert!(find("exec").is_some());
        assert!(find("help").is_some());
        assert!(find("nope").is_none());
    }
}
