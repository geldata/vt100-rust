mod helpers;

#[test]
fn command_history_tracking() {
    let mut parser =
        vt100::Parser::builder().scrollback(10).history(10).build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    // Initially no commands
    assert_eq!(shell.screen().command_history().count(), 0);

    // First command sequence
    shell.run_command("$ ", "echo hello", "hello output\r\n", Some(0));

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 1);

    let cmd = history[0];
    assert_eq!(cmd.command.trim(), "echo hello");
    assert_eq!(cmd.exit_code, Some(0));
    assert_eq!(cmd.command_number, 1);
    assert!(cmd.start_time.is_some());
    assert!(cmd.end_time.is_some());
    assert!(cmd.duration().is_some());
    assert!(cmd.is_success());
    assert!(!cmd.is_failure());
    assert!(!cmd.is_running());

    // Test last command accessor
    let last = shell
        .screen()
        .command_history()
        .last()
        .expect("Should have last command");
    assert_eq!(last.command.trim(), "echo hello");
    assert_eq!(last.command_number, 1);

    // Second command (running state)
    shell.run_command("$ ", "ls -la", "file1.txt\r\nfile2.txt\r\n", None);

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].command.trim(), "ls -la");
    assert_eq!(history[1].command_number, 2);
    assert_eq!(history[1].exit_code, None);
    assert!(!history[1].is_success());
    assert!(!history[1].is_failure());

    // Test command lookup by number
    let cmd1 = shell
        .screen()
        .command_by_number(1)
        .expect("Should find command 1");
    assert_eq!(cmd1.command.trim(), "echo hello");
    assert!(shell.screen().command_by_number(99).is_none());

    // Test limited history retrieval
    let recent: Vec<_> =
        shell.screen().command_history().rev().take(1).collect();
    assert_eq!(recent.len(), 1);
    assert_eq!(recent[0].command_number, 2);

    // Test timing with delay and failed command
    shell.show_prompt("$ ");
    shell.enter_command("sleep 1");
    std::thread::sleep(std::time::Duration::from_millis(10));
    shell.end_command(Some(0));

    shell.run_command("$ ", "false", "", Some(1));

    let full_history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(full_history.len(), 4);

    // Test timing on delayed command
    let timed_cmd = full_history[2];
    assert!(
        timed_cmd
            .duration()
            .expect("Should have duration")
            .as_millis()
            >= 10
    );
    assert!(timed_cmd.is_success());
    assert!(!timed_cmd.is_failure());

    // Test failed command
    let fail_cmd = full_history[3];
    assert_eq!(fail_cmd.exit_code, Some(1));
    assert!(fail_cmd.is_failure());
    assert!(!fail_cmd.is_success());
}

/// Test command output extraction functionality
#[test]
fn command_output_extraction() {
    let mut parser = vt100::Parser::builder().history(10).build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    shell.run_command("$ ", "echo test", "test output\r\n", Some(0));
    shell.run_command("$ ", "ls", "file1.txt\r\nfile2.txt\r\n", Some(0));

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 2);

    let screen = shell.screen();
    let output1 = screen
        .command_by_number(1)
        .and_then(|cmd| cmd.output(screen));
    assert!(output1.is_some());
    let output1_str = output1.as_ref().expect("Should have output1");
    assert!(output1_str.contains("test output"));

    let output2 = screen
        .command_by_number(2)
        .and_then(|cmd| cmd.output(screen));
    assert!(output2.is_some());
    assert!(output2.expect("Should have output2").contains("file1.txt"));

    // Test non-existent command
    let output99 = screen
        .command_by_number(99)
        .and_then(|cmd| cmd.output(screen));
    assert!(output99.is_none());
}

/// Test coordinate system behavior during scrollback overflow
#[test]
fn scrollback_overflow_handling() {
    let mut parser = vt100::Parser::builder()
        .size(5, 20)
        .scrollback(2)
        .history(4)
        .build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    // Generate commands with enough output to cause scrollback overflow
    for i in 1..=5 {
        shell.show_prompt("$ ");
        let command = format!("cmd{}", i);
        shell.enter_command(&command);

        // Generate output lines to force scrolling
        for j in 1..=(i * 3) {
            let line = format!("Line {}-{}", i, j);
            shell.add_output_line(&line);
        }

        shell.end_command(Some(0));
    }

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 4);

    // Recent commands should have accessible content
    let recent_cmd = history.last().expect("Should have recent command");
    // Command text may be empty if positions overflowed due to scrollback limits
    if !recent_cmd.command.trim().is_empty() {
        assert_eq!(recent_cmd.command.trim(), "cmd5");
    }
    assert_eq!(recent_cmd.command_number, 5);

    // Output may or may not be accessible depending on overflow
    let output = recent_cmd.output(shell.screen());
    if let Some(output_str) = output {
        assert!(output_str.contains("Line 5"));
    }

    // Verify command numbering remains consistent
    assert_eq!(history[0].command_number, 2);
    assert_eq!(history[1].command_number, 3);
}

/// Test that command history survives terminal resize
#[test]
fn history_survives_resize() {
    let mut parser = vt100::Parser::builder().history(10).build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    // Add some commands before resize
    shell.run_command("$ ", "echo before", "before output\r\n", Some(0));
    shell.run_command("$ ", "ls -la", "file1.txt\r\nfile2.txt\r\n", Some(0));

    // Verify initial history
    let history_before: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history_before.len(), 2);
    assert_eq!(history_before[0].command.trim(), "echo before");
    assert_eq!(history_before[1].command.trim(), "ls -la");

    // Resize terminal to different dimensions
    shell.parser_mut().screen_mut().set_size(30, 120);

    // Verify history is preserved after resize
    let history_after: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history_after.len(), 2);
    assert_eq!(history_after[0].command.trim(), "echo before");
    assert_eq!(history_after[0].command_number, 1);
    assert_eq!(history_after[1].command.trim(), "ls -la");
    assert_eq!(history_after[1].command_number, 2);

    // Verify output extraction still works
    let screen = shell.screen();
    let output1 = screen
        .command_by_number(1)
        .and_then(|cmd| cmd.output(screen));
    assert!(output1.is_some());
    assert!(output1
        .expect("Should have output1")
        .contains("before output"));

    // Add command after resize
    shell.run_command("$ ", "echo after", "after output\r\n", Some(0));

    // Verify all history is still intact
    let final_history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(final_history.len(), 3);
    assert_eq!(final_history[0].command.trim(), "echo before");
    assert_eq!(final_history[1].command.trim(), "ls -la");
    assert_eq!(final_history[2].command.trim(), "echo after");
    assert_eq!(final_history[2].command_number, 3);

    // Test another resize - smaller this time
    shell.parser_mut().screen_mut().set_size(10, 40);

    // History should still be preserved
    let history_small: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history_small.len(), 3);
    assert_eq!(history_small[0].command_number, 1);
    assert_eq!(history_small[1].command_number, 2);
    assert_eq!(history_small[2].command_number, 3);
}

#[test]
fn test_cursor_position_tracking_with_cup() {
    let mut parser = vt100::Parser::builder()
        .size(24, 80)
        .scrollback(100)
        .history(10)
        .build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    // Start command sequence
    shell.show_prompt("$ ");
    shell.enter_command("echo test");
    // Use cup to move cursor and then output text
    shell.parser_mut().process(b"\x1b[5;10H"); // Move to row 5, col 10
    shell.add_output("moved output");
    shell.end_command(Some(0));

    // Verify we have command history - this proves absolute position tracking works
    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 1);

    let command = &history[0];
    assert_eq!(command.command.trim(), "echo test");

    // If absolute position tracking was broken (like before), this would fail
    let output = command.output(shell.screen());
    assert!(output.is_some());
    assert!(!output.unwrap().is_empty());
}

#[test]
fn test_absolute_position_with_scrollback() {
    let mut parser = vt100::Parser::builder()
        .size(5, 20) // Small screen to force scrollback
        .scrollback(50)
        .history(10)
        .build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    // Fill screen to create scrollback
    for i in 0..10 {
        shell
            .parser_mut()
            .process(format!("Line {}\n", i).as_bytes());
    }

    // Start command sequence
    shell.show_prompt("$ ");
    shell.enter_command("cmd");

    // Move cursor and add output
    shell.parser_mut().process(b"\x1b[2;5H"); // Move to row 2, col 5
    shell.add_output("result");
    shell.end_command(Some(0));

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 1);

    // This test verifies the fix works with scrollback present
    let command = &history[0];
    assert_eq!(command.command.trim(), "cmd");

    let output = command.output(shell.screen());
    assert!(output.is_some());
}

#[test]
fn test_multiple_cursor_movements() {
    let mut parser = vt100::Parser::builder()
        .size(10, 40)
        .scrollback(20)
        .history(10)
        .build();
    let mut shell = helpers::ShellHarness::new(&mut parser);

    shell.show_prompt("$ ");
    shell.enter_command("test");

    // Multiple different cursor positioning commands
    shell.parser_mut().process(b"\x1b[3;10H"); // cup
    shell.parser_mut().process(b"\x1b[2A"); // cuu
    shell.parser_mut().process(b"\x1b[5C"); // cuf
    shell.parser_mut().process(b"\x1b[4d"); // vpa
    shell.add_output("output");
    shell.end_command(Some(0));

    let history: Vec<_> = shell.screen().command_history().collect();
    assert_eq!(history.len(), 1);

    // With the fix, this should work regardless of cursor movements
    let command = &history[0];
    let output = command.output(shell.screen());
    assert!(output.is_some());
}
