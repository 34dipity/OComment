pub fn suggested_command(report: &str, marker: &str) -> Vec<String> {
    let line = report
        .lines()
        .find_map(|line| line.strip_prefix(marker))
        .unwrap_or_else(|| panic!("no {marker} in {report}"));
    let mut commands = serde_json::Deserializer::from_str(line).into_iter::<Vec<String>>();
    let command = commands.next().unwrap().unwrap();
    assert_eq!(command[0], "ocomment");
    command
}

pub fn assert_no_commands(report: &str) {
    for marker in ["RECHECK ", "TIDY-ALL ", "REMOVE-ALL "] {
        assert!(
            !report.lines().any(|line| line.starts_with(marker)),
            "{report}"
        );
    }
}
