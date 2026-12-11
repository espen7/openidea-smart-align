// Copyright 2026 espen7
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Smart Align plugin for OpenIDEA.
//!
//! Provides automatic vertical code alignment around assignments (`=`, `:=`,
//! `+=`, `-=`, `*=`, `/=`), colons (`:`), fat arrows (`=>`), commas (`,`),
//! and trailing comments (`//`, `#`, `--`), supporting both cursor-based
//! scope-aware block detection and explicit text selections.

pub mod aligner;

use openidea_plugin::{Context, Error, Invocation, LogLevel, Plugin, host, register_plugin};

/// OpenIDEA plugin instance implementing the `align` editor command.
#[derive(Default)]
pub struct SmartAlign;

impl Plugin for SmartAlign {
    fn activate(&mut self, ctx: &Context) -> Result<(), Error> {
        host::log(
            LogLevel::Info,
            &format!("{} {} activated", ctx.plugin_id, ctx.plugin_version),
        );
        Ok(())
    }

    fn run_command(
        &mut self,
        id: &str,
        ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            "align" => {
                let editor = ctx.editor().ok_or("no file is open in the editor")?;
                let selections = editor.selections()?;

                // Retry once if the user edits the document between reading and applying.
                for attempt in 0..2 {
                    let doc = editor.document()?;
                    let edits = aligner::compute_block_edits(&doc.text, &selections);
                    if edits.is_empty() {
                        return Ok(None);
                    }
                    match editor.apply_edits(doc.version, &edits) {
                        Err(Error::Stale) if attempt == 0 => continue,
                        Ok(_) => return Ok(None),
                        Err(err) => return Err(err),
                    }
                }
                Err(Error::Stale)
            }
            other => Err(Error::NotFound(format!("command {other}"))),
        }
    }
}

register_plugin!(SmartAlign);

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    #[test]
    fn align_command_auto_detects_block_around_cursor() {
        let host = MockHost::install();
        host.open_editor(
            "/project/sample.ts",
            "typescript",
            "const a = 1;\nconst longer = 2;\n\nconst untouched   = 3;",
            &[(0, 0, 0, 0)],
        );

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(
            host.editor_text(),
            "const a      = 1;\nconst longer = 2;\n\nconst untouched   = 3;"
        );
        assert_eq!(host.editor_version(), 2, "applied as one undoable edit");
    }

    #[test]
    fn align_command_uses_explicit_selection() {
        let host = MockHost::install();
        host.open_editor(
            "/project/sample.json",
            "json",
            "{\n  \"a\" : 1,\n  \"longer\" : 2,\n  \"outside\" : 3\n}",
            &[(1, 0, 3, 0)],
        );

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(
            host.editor_text(),
            "{\n  \"a\"     : 1,\n  \"longer\": 2,\n  \"outside\" : 3\n}"
        );
    }

    #[test]
    fn align_command_is_noop_when_already_aligned() {
        let host = MockHost::install();
        host.open_editor(
            "/project/sample.rs",
            "rust",
            "let a = 1;\nlet b = 2;",
            &[(0, 0, 0, 0)],
        );

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(host.editor_version(), 1, "no edit emitted when already aligned");
    }

    #[test]
    fn align_command_requires_editor_write_capability() {
        let host = MockHost::install().with_capabilities(&["editor.read"]);
        host.open_editor("/project/a.rs", "rust", "let a = 1;\nlet bb = 2;", &[(0, 0, 0, 0)]);

        let err = SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap_err();
        assert_eq!(err, Error::Denied("editor.write".into()));
    }

    #[test]
    fn align_command_preserves_multiline_template_with_cursor_inside() {
        let host = MockHost::install();
        let source = "\
const before = 1;
const beforeLong = 2;

const template = `
  a = 1
  longer = 2
`;";
        host.open_editor(
            "/project/template.ts",
            "typescript",
            source,
            &[(4, 4, 4, 4), (0, 0, 0, 0)],
        );

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(
            host.editor_text(),
            "\
const before     = 1;
const beforeLong = 2;

const template = `
  a = 1
  longer = 2
`;"
        );
    }

    #[test]
    fn align_command_preserves_multiline_template_when_selection_starts_in_continuation() {
        let host = MockHost::install();
        let source = "\
const template = `
  a = 1
  longer = 2
`;
const after = 3;
const longerAfter = 4;";
        host.open_editor(
            "/project/template_sel.ts",
            "typescript",
            source,
            &[(1, 2, 5, 22)],
        );

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(
            host.editor_text(),
            "\
const template = `
  a = 1
  longer = 2
`;
const after       = 3;
const longerAfter = 4;"
        );
    }

    #[test]
    fn align_command_preserves_multiline_template_with_only_caret_inside() {
        let host = MockHost::install();
        let source = "\
const template = `
  a = 1
  longer = 2
`;";
        host.open_editor("/project/only_template.ts", "typescript", source, &[(1, 2, 1, 2)]);

        SmartAlign
            .run_command("align", &host.invocation(), None)
            .unwrap();

        assert_eq!(host.editor_text(), source);
        assert_eq!(host.editor_version(), 1, "no edit emitted inside literal");
    }

    #[test]
    fn align_command_handles_kotlin_generics_go_walrus_rust_match_lua_and_cjk() {
        let host = MockHost::install();

        host.open_editor(
            "/project/Sample.kt",
            "kotlin",
            "private val components: MutableList<HeroComponentData> = mutableListOf()\nprivate val attributesCache: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)",
            &[(0, 0, 0, 0)],
        );
        SmartAlign.run_command("align", &host.invocation(), None).unwrap();
        assert_eq!(
            host.editor_text(),
            "private val components     : MutableList<HeroComponentData>     = mutableListOf()\nprivate val attributesCache: MutableMap<Boolean, Map<Int, Int>> = HashMap(2)"
        );

        host.open_editor(
            "/project/main.go",
            "go",
            "a := 1\nlongerVar = 2",
            &[(0, 0, 0, 0)],
        );
        SmartAlign.run_command("align", &host.invocation(), None).unwrap();
        assert_eq!(host.editor_text(), "a         := 1\nlongerVar  = 2");

        host.open_editor(
            "/project/match.rs",
            "rust",
            "Some(x) => handle(x),\nNone => fallback(),",
            &[(0, 0, 0, 0)],
        );
        SmartAlign.run_command("align", &host.invocation(), None).unwrap();
        assert_eq!(
            host.editor_text(),
            "Some(x) => handle(x),\nNone    => fallback(),"
        );

        host.open_editor(
            "/project/init.lua",
            "lua",
            "local a = 1 -- first\nlocal longer = 200 -- second",
            &[(0, 0, 0, 0)],
        );
        SmartAlign.run_command("align", &host.invocation(), None).unwrap();
        assert_eq!(
            host.editor_text(),
            "local a      = 1   -- first\nlocal longer = 200 -- second"
        );

        host.open_editor(
            "/project/cjk.json",
            "json",
            "{\n  \"姓名\": \"张三\",\n  \"age\": 18,\n}",
            &[(1, 0, 1, 0)],
        );
        SmartAlign.run_command("align", &host.invocation(), None).unwrap();
        assert_eq!(
            host.editor_text(),
            "{\n  \"姓名\": \"张三\",\n  \"age\" : 18,\n}"
        );
    }
}
