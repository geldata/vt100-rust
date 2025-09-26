mod helpers;

#[test]
fn title_icon_name() {
    #[derive(Default)]
    struct Window {
        title: String,
        icon_name: String,
    }
    impl vt100::Callbacks for Window {
        fn set_window_icon_name(
            &mut self,
            _: &mut vt100::Screen,
            icon_name: &[u8],
        ) {
            self.icon_name =
                std::str::from_utf8(icon_name).unwrap().to_string();
        }
        fn set_window_title(&mut self, _: &mut vt100::Screen, title: &[u8]) {
            self.title = std::str::from_utf8(title).unwrap().to_string();
        }
    }

    let mut parser =
        vt100::Parser::new_with_callbacks(24, 80, 0, Window::default());
    assert_eq!(parser.callbacks().icon_name, "");
    assert_eq!(parser.callbacks().title, "");
    parser.process(b"\x1b]1;icon_name\x07");
    assert_eq!(parser.callbacks().icon_name, "icon_name");
    assert_eq!(parser.callbacks().title, "");
    parser.process(b"\x1b]2;title\x07");
    assert_eq!(parser.callbacks().icon_name, "icon_name");
    assert_eq!(parser.callbacks().title, "title");
    parser.process(b"\x1b]0;both\x07");
    assert_eq!(parser.callbacks().icon_name, "both");
    assert_eq!(parser.callbacks().title, "both");
}

#[test]
fn clipboard() {
    #[derive(Default)]
    struct Clipboard {
        clipboard: std::collections::HashMap<Vec<u8>, Vec<u8>>,
        pasted: Vec<Vec<u8>>,
    }
    impl vt100::Callbacks for Clipboard {
        fn copy_to_clipboard(
            &mut self,
            _: &mut vt100::Screen,
            ty: &[u8],
            data: &[u8],
        ) {
            self.clipboard.insert(ty.to_vec(), data.to_vec());
        }

        fn paste_from_clipboard(&mut self, _: &mut vt100::Screen, ty: &[u8]) {
            self.pasted.push(ty.to_vec());
        }

        fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
            panic!("unhandled osc: {params:?}");
        }
    }

    let mut parser =
        vt100::Parser::new_with_callbacks(24, 80, 0, Clipboard::default());
    assert!(parser.callbacks().clipboard.is_empty());
    assert!(parser.callbacks().pasted.is_empty());
    parser.process(b"\x1b]52;c;?\x07");
    assert!(parser.callbacks().clipboard.is_empty());
    assert_eq!(&parser.callbacks().pasted, &[b"c"]);
    parser.process(b"\x1b]52;c;abcdef==\x07");
    assert_eq!(parser.callbacks().clipboard.len(), 1);
    assert_eq!(
        parser.callbacks().clipboard.get(&b"c"[..]),
        Some(&b"abcdef==".to_vec())
    );
    assert_eq!(&parser.callbacks().pasted, &[b"c"]);
}

#[test]
fn unknown_osc() {
    helpers::fixture("unknown_osc");
}

#[test]
fn osc133_shell_integration() {
    #[derive(Default)]
    struct ShellIntegration {
        prompt_starts: u32,
        prompt_ends: u32,
        command_starts: u32,
        command_ends: Vec<Option<i32>>,
    }

    impl vt100::Callbacks for ShellIntegration {
        fn osc133_prompt_start(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
            self.prompt_starts += 1;
        }

        fn osc133_prompt_end(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
            self.prompt_ends += 1;
        }

        fn osc133_command_start(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
            self.command_starts += 1;
        }

        fn osc133_command_end(
            &mut self,
            _: &mut vt100::Screen,
            exit_code: Option<i32>,
            _metadata: &[&[u8]],
        ) {
            self.command_ends.push(exit_code);
        }
    }

    let mut parser = vt100::Parser::new_with_callbacks(
        24,
        80,
        10,
        ShellIntegration::default(),
    );

    // Test OSC 133;A (prompt start)
    parser.process(b"\x1b]133;A\x07");
    assert_eq!(parser.callbacks().prompt_starts, 1);

    // Test OSC 133;B (prompt end, command input start)
    parser.process(b"\x1b]133;B\x07");
    assert_eq!(parser.callbacks().prompt_ends, 1);

    // Simulate typing a command
    parser.process(b"echo hello");

    // Test OSC 133;C (command execution start)
    parser.process(b"\x1b]133;C\x07");
    assert_eq!(parser.callbacks().command_starts, 1);

    // Test OSC 133;D (command execution end without exit code)
    parser.process(b"\x1b]133;D\x07");
    assert_eq!(parser.callbacks().command_ends.len(), 1);
    assert_eq!(parser.callbacks().command_ends[0], None);

    // Test another command cycle with exit code
    parser.process(b"\x1b]133;A\x07");
    parser.process(b"\x1b]133;B\x07");
    parser.process(b"ls /nonexistent");
    parser.process(b"\x1b]133;C\x07");
    parser.process(b"\x1b]133;D;2\x07"); // Exit code 2

    assert_eq!(parser.callbacks().prompt_starts, 2);
    assert_eq!(parser.callbacks().prompt_ends, 2);
    assert_eq!(parser.callbacks().command_starts, 2);
    assert_eq!(parser.callbacks().command_ends.len(), 2);
    assert_eq!(parser.callbacks().command_ends[1], Some(2));
}

#[test]
fn osc133_with_metadata() {
    #[derive(Default)]
    struct MetadataTracker {
        prompt_metadata: Vec<Vec<Vec<u8>>>,
        command_metadata: Vec<Vec<Vec<u8>>>,
    }

    impl vt100::Callbacks for MetadataTracker {
        fn osc133_prompt_start(
            &mut self,
            _: &mut vt100::Screen,
            metadata: &[&[u8]],
        ) {
            self.prompt_metadata
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }

        fn osc133_prompt_end(
            &mut self,
            _: &mut vt100::Screen,
            metadata: &[&[u8]],
        ) {
            self.prompt_metadata
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }

        fn osc133_command_start(
            &mut self,
            _: &mut vt100::Screen,
            metadata: &[&[u8]],
        ) {
            self.command_metadata
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }

        fn osc133_command_end(
            &mut self,
            _: &mut vt100::Screen,
            _exit_code: Option<i32>,
            metadata: &[&[u8]],
        ) {
            self.command_metadata
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }
    }

    let mut parser = vt100::Parser::new_with_callbacks(
        24,
        80,
        10,
        MetadataTracker::default(),
    );

    // Test OSC 133;A with metadata
    parser.process(b"\x1b]133;A;events=1\x07");
    assert_eq!(parser.callbacks().prompt_metadata.len(), 1);
    assert_eq!(
        parser.callbacks().prompt_metadata[0],
        vec![b"events=1".to_vec()]
    );

    // Test OSC 133;B with multiple metadata parameters
    parser.process(b"\x1b]133;B;user=alice;pwd=/home/alice\x07");
    assert_eq!(parser.callbacks().prompt_metadata.len(), 2);
    assert_eq!(
        parser.callbacks().prompt_metadata[1],
        vec![b"user=alice".to_vec(), b"pwd=/home/alice".to_vec()]
    );

    // Test OSC 133;C with metadata
    parser.process(b"\x1b]133;C;time=1234567890\x07");
    assert_eq!(parser.callbacks().command_metadata.len(), 1);
    assert_eq!(
        parser.callbacks().command_metadata[0],
        vec![b"time=1234567890".to_vec()]
    );

    // Test OSC 133;D with exit code and metadata
    parser.process(b"\x1b]133;D;0;duration=5.2;cwd=/tmp\x07");
    assert_eq!(parser.callbacks().command_metadata.len(), 2);
    assert_eq!(
        parser.callbacks().command_metadata[1],
        vec![b"duration=5.2".to_vec(), b"cwd=/tmp".to_vec()]
    );
}

#[test]
fn osc133_metadata_edge_cases() {
    #[derive(Default)]
    struct EdgeCaseTracker {
        metadata_calls: Vec<Vec<Vec<u8>>>,
    }

    impl vt100::Callbacks for EdgeCaseTracker {
        fn osc133_prompt_start(
            &mut self,
            _: &mut vt100::Screen,
            metadata: &[&[u8]],
        ) {
            self.metadata_calls
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }

        fn osc133_command_end(
            &mut self,
            _: &mut vt100::Screen,
            _exit_code: Option<i32>,
            metadata: &[&[u8]],
        ) {
            self.metadata_calls
                .push(metadata.iter().map(|m| m.to_vec()).collect());
        }

        // Other callbacks don't need to be implemented for this test
        fn osc133_prompt_end(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
        }
        fn osc133_command_start(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
        }
    }

    let mut parser = vt100::Parser::new_with_callbacks(
        24,
        80,
        10,
        EdgeCaseTracker::default(),
    );

    // Test empty metadata
    parser.process(b"\x1b]133;A\x07");
    assert_eq!(parser.callbacks().metadata_calls.len(), 1);
    assert_eq!(parser.callbacks().metadata_calls[0], Vec::<Vec<u8>>::new());

    // Test single empty metadata parameter
    parser.process(b"\x1b]133;A;\x07");
    assert_eq!(parser.callbacks().metadata_calls.len(), 2);
    assert_eq!(parser.callbacks().metadata_calls[1], vec![b"".to_vec()]);

    // Test metadata with special characters
    parser.process(
        b"\x1b]133;A;path=/tmp/file with spaces;key=value=with=equals\x07",
    );
    assert_eq!(parser.callbacks().metadata_calls.len(), 3);
    assert_eq!(
        parser.callbacks().metadata_calls[2],
        vec![
            b"path=/tmp/file with spaces".to_vec(),
            b"key=value=with=equals".to_vec()
        ]
    );

    // Test command end with non-numeric exit code (should be None)
    parser.process(b"\x1b]133;D;invalid;metadata=value\x07");
    assert_eq!(parser.callbacks().metadata_calls.len(), 4);
    assert_eq!(
        parser.callbacks().metadata_calls[3],
        vec![b"metadata=value".to_vec()]
    );

    // Test command end with negative exit code
    parser.process(b"\x1b]133;D;-1;error=true\x07");
    assert_eq!(parser.callbacks().metadata_calls.len(), 5);
    assert_eq!(
        parser.callbacks().metadata_calls[4],
        vec![b"error=true".to_vec()]
    );
}

#[test]
fn osc133_unknown_sequence_type() {
    #[derive(Default)]
    struct UnhandledTracker {
        unhandled_calls: Vec<Vec<Vec<u8>>>,
    }

    impl vt100::Callbacks for UnhandledTracker {
        fn unhandled_osc(&mut self, _: &mut vt100::Screen, params: &[&[u8]]) {
            self.unhandled_calls
                .push(params.iter().map(|p| p.to_vec()).collect());
        }

        // Implement required OSC 133 methods as no-ops
        fn osc133_prompt_start(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
        }
        fn osc133_prompt_end(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
        }
        fn osc133_command_start(
            &mut self,
            _: &mut vt100::Screen,
            _metadata: &[&[u8]],
        ) {
        }
        fn osc133_command_end(
            &mut self,
            _: &mut vt100::Screen,
            _exit_code: Option<i32>,
            _metadata: &[&[u8]],
        ) {
        }
    }

    let mut parser = vt100::Parser::new_with_callbacks(
        24,
        80,
        10,
        UnhandledTracker::default(),
    );

    // Test unknown OSC 133 sequence type
    parser.process(b"\x1b]133;X;metadata=value\x07");
    assert_eq!(parser.callbacks().unhandled_calls.len(), 1);
    assert_eq!(
        parser.callbacks().unhandled_calls[0],
        vec![b"133".to_vec(), b"X".to_vec(), b"metadata=value".to_vec()]
    );

    // Test OSC 133 with no sequence type
    parser.process(b"\x1b]133\x07");
    assert_eq!(parser.callbacks().unhandled_calls.len(), 2);
    assert_eq!(parser.callbacks().unhandled_calls[1], vec![b"133".to_vec()]);
}
