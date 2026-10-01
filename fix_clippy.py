import re

with open('src-tauri/crates/domain/src/custom_project.rs', 'r') as f:
    content = f.read()

content = content.replace("pub fn from_str(raw: &str) -> ProjectTaskType", "#[allow(clippy::should_implement_trait)]\n    pub fn from_str(raw: &str) -> ProjectTaskType")
content = content.replace("pub fn from_str(raw: &str) -> VersionSource", "#[allow(clippy::should_implement_trait)]\n    pub fn from_str(raw: &str) -> VersionSource")

with open('src-tauri/crates/domain/src/custom_project.rs', 'w') as f:
    f.write(content)
