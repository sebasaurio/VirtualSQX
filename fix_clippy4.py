import re

with open('src-tauri/crates/application/src/use_cases.rs', 'r') as f:
    content = f.read()

content = content.replace(
    'all.sort_by(|a, b| b.strategy.last_seen_at.cmp(&a.strategy.last_seen_at));',
    'all.sort_by_key(|a| std::cmp::Reverse(a.strategy.last_seen_at));'
)

with open('src-tauri/crates/application/src/use_cases.rs', 'w') as f:
    f.write(content)
