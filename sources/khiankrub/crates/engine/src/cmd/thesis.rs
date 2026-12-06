//! Commands for Thai 5-chapter thesis layout (`thesis.*`).

use serde_json::{Value, json};
use wordcraft_doc::{Block, Path, StoryRef};

use super::sel_result;
use crate::thesis::{
    ThesisBibStyle, ThesisMetadata, ThesisProfile, apply_thesis_metadata, apply_thesis_styles, audit_thesis_citations, auto_fix_thesis_format,
    check_thesis_format, create_thesis_template_with_meta, format_thesis_tables, import_bibliography_sources, import_thesis_markdown_with_meta,
    make_equation_paragraph, rebuild_thesis_bibliography, update_all_thesis_lists,
};
use crate::{CmdError, CommandSpec, p};

fn resolve_profile(v: &Value) -> Result<ThesisProfile, CmdError> {
    if let Some(obj) = v.get("profile").filter(|x| x.is_object()) {
        return serde_json::from_value(obj.clone()).map_err(|e| CmdError::Params(format!("invalid profile: {e}")));
    }
    if let Some(id) = p::str(v, "profile") {
        return ThesisProfile::by_id(id).ok_or_else(|| CmdError::Params(format!("unknown thesis profile `{id}`")));
    }
    Ok(ThesisProfile::default())
}

fn resolve_metadata(v: &Value) -> Result<ThesisMetadata, CmdError> {
    if let Some(obj) = v.get("meta").filter(|x| x.is_object()) {
        return serde_json::from_value(obj.clone()).map_err(|e| CmdError::Params(format!("invalid metadata: {e}")));
    }
    Ok(ThesisMetadata::default())
}

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("thesis.presets", "Thesis Profiles", "Thesis", |_, _| {
            Ok(json!({ "presets": ThesisProfile::presets() }))
        })
        .pure(),
        CommandSpec::new("thesis.newTemplate", "New 5-Chapter Thesis Template", "Thesis", |s, v| {
            let profile = resolve_profile(v)?;
            let meta = resolve_metadata(v)?;
            let generated = create_thesis_template_with_meta(&profile, &meta)?;
            s.doc = generated.doc;
            s.clamp_selection();
            sel_result(s)
        })
        .params(r#"{"profile"?: "standard-th|roman-front|compact-1in" | ThesisProfile, "meta"?: ThesisMetadata}"#),
        CommandSpec::new("thesis.applyMetadata", "Apply Thesis Cover & Metadata", "Thesis", |s, v| {
            let profile = resolve_profile(v)?;
            let meta = resolve_metadata(v)?;
            apply_thesis_metadata(s, &meta, &profile)?;
            sel_result(s)
        })
        .params(r#"{"meta": ThesisMetadata, "profile"?: ...}"#),
        CommandSpec::new("thesis.applyProfile", "Apply Thesis Profile", "Thesis", |s, v| {
            let profile = resolve_profile(v)?;
            apply_thesis_styles(&mut s.doc, &profile);
            format_thesis_tables(&mut s.doc);
            sel_result(s)
        })
        .params(r#"{"profile"?: "standard-th|roman-front|compact-1in" | ThesisProfile}"#),
        CommandSpec::new("thesis.updateAll", "Update TOC, Captions & Lists", "Thesis", |s, _| {
            format_thesis_tables(&mut s.doc);
            update_all_thesis_lists(s)?;
            sel_result(s)
        }),
        CommandSpec::new("thesis.insertEquation", "Insert Numbered Equation", "Thesis", |s, v| {
            let latex = p::req_str(v, "latex")?;
            let number = p::str(v, "number").unwrap_or("1.1");
            let profile = resolve_profile(v)?;
            let para = make_equation_paragraph(&profile, latex, number);
            let at = s.sel.focus.path.0.first().copied().unwrap_or(0) as usize;
            let insert_at = at.saturating_add(1).min(s.doc.body.len());
            s.doc.insert_block(StoryRef::Body, &Path::top(insert_at), Block::Para(para))?;
            s.clamp_selection();
            sel_result(s)
        })
        .params(r#"{"latex": string, "number"?: string, "profile"?: ...}"#),
        CommandSpec::new("thesis.importMarkdown", "Import Markdown as 5-Chapter Thesis", "Thesis", |s, v| {
            let md = p::req_str(v, "markdown")?;
            let profile = resolve_profile(v)?;
            let meta = resolve_metadata(v)?;
            let generated = import_thesis_markdown_with_meta(md, &profile, &meta)?;
            s.doc = generated.doc;
            s.clamp_selection();
            sel_result(s)
        })
        .params(r#"{"markdown": string, "profile"?: ..., "meta"?: ThesisMetadata}"#),
        CommandSpec::new("thesis.checkFormat", "Check Thesis Format Rules", "Thesis", |s, v| {
            let profile = resolve_profile(v)?;
            let report = check_thesis_format(&s.doc, &profile);
            serde_json::to_value(report).map_err(|e| CmdError::Failed(e.to_string()))
        })
        .pure()
        .params(r#"{"profile"?: "standard-th|roman-front|compact-1in" | ThesisProfile}"#),
        CommandSpec::new("thesis.autoFix", "Auto-Fix Thesis Format Issues", "Thesis", |s, v| {
            let profile = resolve_profile(v)?;
            let fixed = auto_fix_thesis_format(&mut s.doc, &profile);
            let report = check_thesis_format(&s.doc, &profile);
            Ok(json!({ "fixed": fixed, "report": report }))
        })
        .params(r#"{"profile"?: "standard-th|roman-front|compact-1in" | ThesisProfile}"#),
        CommandSpec::new("thesis.importBib", "Import BibTeX or RIS Sources", "Thesis", |s, v| {
            let text = p::req_str(v, "text")?;
            let added = import_bibliography_sources(&mut s.doc, text);
            Ok(json!({ "added": added, "totalSources": s.doc.sources.len() }))
        })
        .params(r#"{"text": string (BibTeX or RIS content)}"#),
        CommandSpec::new("thesis.rebuildBibliography", "Rebuild Sorted Thesis Bibliography", "Thesis", |s, v| {
            let style = p::str(v, "style").and_then(ThesisBibStyle::parse).unwrap_or(ThesisBibStyle::Apa7);
            let count = rebuild_thesis_bibliography(s, style);
            Ok(json!({ "entries": count, "style": style }))
        })
        .params(r#"{"style"?: "apa7|ieee"}"#),
        CommandSpec::new("thesis.auditCitations", "Audit In-Text Citations vs Sources", "Thesis", |s, _| {
            let audit = audit_thesis_citations(&s.doc);
            serde_json::to_value(audit).map_err(|e| CmdError::Failed(e.to_string()))
        })
        .pure(),
    ]
}
