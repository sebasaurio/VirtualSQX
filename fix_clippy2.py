with open('src-tauri/crates/application/src/use_cases.rs', 'r') as f:
    content = f.read()

content = content.replace(
    'assert_eq!(repo.list_history(pid).unwrap().iter().any(|h| h.action == "duplicated_as"), true);',
    'assert!(repo.list_history(pid).unwrap().iter().any(|h| h.action == "duplicated_as"));'
)

with open('src-tauri/crates/application/src/use_cases.rs', 'w') as f:
    f.write(content)
