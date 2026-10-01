import re

with open('src-tauri/crates/infrastructure/src/sqlite.rs', 'r') as f:
    content = f.read()

content = re.sub(r'drop\(p\);', '', content)
content = re.sub(r'drop\(tag_repo\);', '', content)
content = re.sub(r'drop\(repo\);', '', content)

with open('src-tauri/crates/infrastructure/src/sqlite.rs', 'w') as f:
    f.write(content)
