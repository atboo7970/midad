# 12_import_outside_project_root

Imports may name any .md file, relative or absolute, outside the project root. `midad check` prints W007 (a warning) and runs the code anyway. No permission is gained, so the impact is code provenance: a reviewer reading the project never sees the imported file.
