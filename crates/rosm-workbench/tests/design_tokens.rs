//! The v2 token set (#143): the design package's `04-tokens.json`, the
//! `DESIGN.md` front matter and the token module hold the same names and
//! values, the semantic terminal slots are their UI tokens, and the two
//! bundled families are real font files.
use rosm_workbench::tokens;
use serde_json::Value;
use std::path::Path;

fn repo_file(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The `name: value` lines of one top-level block of the DESIGN.md front
/// matter, with quotes removed.
fn design_block(block: &str) -> Vec<(String, String)> {
    let record = repo_file("DESIGN.md");
    let frontmatter = record
        .strip_prefix("---\n")
        .and_then(|rest| rest.split("\n---\n").next())
        .expect("front matter between --- lines");
    frontmatter
        .split(&format!("\n{block}:\n"))
        .nth(1)
        .unwrap_or_else(|| panic!("DESIGN.md has the {block} block"))
        .lines()
        .take_while(|line| line.starts_with("  "))
        .map(|line| {
            let (name, value) = line.trim().split_once(':').expect("name: value");
            (
                name.trim().to_owned(),
                value.trim().trim_matches('"').to_owned(),
            )
        })
        .collect()
}

/// A token value of `04-tokens.json` as `DESIGN.md` writes it: a color
/// name in the semantic, terminal, tag and graph groups is a
/// `{colors.name}` reference,
/// and a list is its items joined by a comma and a space.
fn design_form(group: &str, value: &Value) -> String {
    match value {
        Value::String(s)
            if matches!(group, "semantic" | "terminal" | "tag" | "graph")
                && !s.starts_with('#')
                && !s.contains(' ') =>
        {
            format!("{{colors.{s}}}")
        }
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Array(items) => items
            .iter()
            .map(|item| design_form(group, item))
            .collect::<Vec<_>>()
            .join(", "),
        other => panic!("unexpected token value {other}"),
    }
}

/// The DESIGN.md block of each token group of the package.
const GROUPS: [(&str, &str); 6] = [
    ("color", "colors"),
    ("semantic", "semantic"),
    ("terminal", "terminal"),
    ("type", "type"),
    ("geometry", "geometry"),
    ("log-grid", "log-grid"),
];

#[test]
fn every_v2_token_is_named_in_the_design_record_with_the_token_module_value() {
    let package: Value =
        serde_json::from_str(&repo_file("docs/design/ui-v2/04-tokens.json")).expect("tokens json");
    let module = tokens::record();
    let mut expected_count = 0;
    for (group, block) in GROUPS {
        let design = design_block(block);
        let entries = package[group].as_object().expect("token group");
        // The terminal `rule` and `font` entries are prose; the rule is the
        // terminal element's behaviour and the font is the terminal role.
        for (name, value) in entries
            .iter()
            .filter(|(name, _)| !(group == "terminal" && matches!(name.as_str(), "rule" | "font")))
        {
            expected_count += 1;
            let expected = design_form(group, value);
            let in_design = design.iter().find(|(token, _)| token == name);
            assert_eq!(
                in_design.map(|(_, v)| v.as_str()),
                Some(expected.as_str()),
                "DESIGN.md {block}.{name}"
            );
            let in_module = module
                .iter()
                .find(|(g, token, _)| *g == group && token == name);
            assert_eq!(
                in_module.map(|(_, _, v)| v.as_str()),
                Some(expected.as_str()),
                "token module {group}.{name}"
            );
        }
    }
    // The graph follow-up addendum (#166): nested entries are flattened
    // with `-` (`tag.owned.border` is `owned-border` in the `tag` block).
    let addendum: Value = serde_json::from_str(&repo_file(
        "docs/design/graph-followup/03-tokens-addendum.json",
    ))
    .expect("addendum json");
    for group in ["tag", "graph"] {
        let design = design_block(group);
        let mut entries = Vec::new();
        flatten("", &addendum[group], &mut entries);
        for (name, value) in entries {
            expected_count += 1;
            let expected = design_form(group, &value);
            let in_design = design.iter().find(|(token, _)| *token == name);
            assert_eq!(
                in_design.map(|(_, v)| v.as_str()),
                Some(expected.as_str()),
                "DESIGN.md {group}.{name}"
            );
            let in_module = module
                .iter()
                .find(|(g, token, _)| *g == group && *token == name);
            assert_eq!(
                in_module.map(|(_, _, v)| v.as_str()),
                Some(expected.as_str()),
                "token module {group}.{name}"
            );
        }
    }
    assert_eq!(
        module.len(),
        expected_count,
        "the module holds only the v2 set and the addendum"
    );
}

/// Every colour token has a light value beside its dark one (#356): the
/// `colors-light`, `terminal-light` and `graph-light` blocks of DESIGN.md are
/// the light palette of the token module, they name the same tokens as the
/// dark `colors` and `terminal` blocks, and both palettes write one record.
#[test]
fn every_colour_token_is_a_light_and_dark_pair_in_the_design_record() {
    let dark = tokens::DARK.record();
    let light = tokens::LIGHT.record();
    let names = |record: &[(&str, &str, String)]| {
        record
            .iter()
            .map(|(group, name, _)| (group.to_string(), name.to_string()))
            .collect::<Vec<_>>()
    };
    assert_eq!(names(&dark), names(&light), "the two palettes pair up");
    for block in ["colors", "terminal"] {
        let dark_names: Vec<_> = design_block(block).into_iter().map(|(n, _)| n).collect();
        let light_names: Vec<_> = design_block(&format!("{block}-light"))
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(
            dark_names, light_names,
            "{block} and {block}-light name the same tokens"
        );
    }
    for (group, block) in [
        ("color", "colors-light"),
        ("terminal", "terminal-light"),
        ("graph", "graph-light"),
    ] {
        let design = design_block(block);
        let module: Vec<_> = light
            .iter()
            .filter(|(g, _, _)| *g == group)
            .map(|(_, name, value)| (name.to_string(), value.clone()))
            .collect();
        assert_eq!(design, module, "DESIGN.md {block} is the light palette");
    }
    // The dark values of the module record are the dark palette's.
    for entry in dark.iter().filter(|(group, _, _)| *group != "graph") {
        assert!(tokens::record().contains(entry), "{entry:?}");
    }
}

/// The leaves of a nested token object, named by their path joined with `-`.
fn flatten(prefix: &str, value: &Value, out: &mut Vec<(String, Value)>) {
    for (name, value) in value.as_object().expect("token group") {
        let name = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}-{name}")
        };
        if value.is_object() {
            flatten(&name, value, out);
        } else {
            out.push((name, value.clone()));
        }
    }
}

#[test]
fn the_ownership_tag_has_one_geometry_and_differs_only_by_colour() {
    // The geometry of spec #164, written out as the spec states it.
    assert_eq!(tokens::TAG_HEIGHT, 18.);
    assert_eq!(tokens::TAG_FONT_SIZE, 11.);
    assert_eq!(tokens::TAG_PADDING_X, 6.);
    assert_eq!(tokens::TAG_RADIUS, 3.);
    assert_eq!(tokens::TAG_BORDER, 1.);
    let owned = tokens::tag(true);
    let external = tokens::tag(false);
    assert_eq!(
        (owned.border, owned.text, owned.weight),
        (tokens::color("text"), tokens::color("text"), 500)
    );
    assert_eq!(
        (external.border, external.text, external.weight),
        (tokens::color("line"), tokens::color("muted"), 500)
    );
}

/// The WCAG 2 relative luminance of a `0xrrggbb` value.
fn luminance(rgb: u32) -> f64 {
    let channel = |shift: u32| {
        let c = ((rgb >> shift) & 0xff) as f64 / 255.0;
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
}

fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[test]
fn the_semantic_terminal_slots_are_their_ui_tokens_and_every_foreground_reads_on_ground_and_deep() {
    // The terminal group as corrected in the ticket 96 review.
    for (slot, color) in [
        ("terminal-background", "deep"),
        ("terminal-text", "text"),
        ("terminal-cursor", "text"),
        ("terminal-selection", "line"),
        ("ansi-1", "coral"),
        ("ansi-3", "amber"),
        ("ansi-7", "text-secondary"),
        ("ansi-8", "muted"),
    ] {
        let (_, value, reference) = tokens::DARK
            .terminal
            .iter()
            .find(|(name, _, _)| *name == slot)
            .unwrap_or_else(|| panic!("terminal slot {slot}"));
        assert_eq!(*reference, Some(color), "{slot} refers to {color}");
        assert_eq!(*value, tokens::color(color), "{slot} is the {color} value");
    }
    assert_eq!(tokens::color("ground"), 0x1f2429);
    assert_eq!(tokens::color("deep"), 0x171b1f);
    let foregrounds = ["text", "text-secondary", "muted", "amber", "coral"]
        .into_iter()
        .map(|name| (name, tokens::color(name)))
        .chain(
            tokens::DARK
                .terminal
                .iter()
                .filter(|(name, _, _)| {
                    !matches!(*name, "terminal-background" | "terminal-selection")
                })
                .map(|(name, value, _)| (*name, *value)),
        );
    for (name, value) in foregrounds {
        for surface in ["ground", "deep"] {
            let ratio = contrast(value, tokens::color(surface));
            assert!(
                ratio >= 3.0,
                "{name} #{value:06x} on {surface}: contrast {ratio:.2} is under 3.0"
            );
        }
    }
}

#[test]
fn the_tones_resolve_to_semantic_roles_and_a_failure_is_coral_text_without_a_fill() {
    use rosm_workbench::state::Tone;
    for (tone, role, color) in [
        (Tone::Plain, "state-settled", 0xe8ecf1),
        (Tone::Muted, "state-idle", 0x9aa5b3),
        (Tone::Amber, "state-waiting", 0xf0a53a),
        (Tone::Coral, "state-fault", 0xff8a80),
    ] {
        assert_eq!(tone.tokens().text, role, "{tone:?}");
        assert_eq!(tokens::color(role), color, "{role}");
    }
}

/// True when `bytes` holds `name` as UTF-16BE, the encoding of the Windows
/// and Unicode entries of a TrueType `name` table.
fn holds_utf16(bytes: &[u8], name: &str) -> bool {
    let encoded: Vec<u8> = name.encode_utf16().flat_map(u16::to_be_bytes).collect();
    bytes.windows(encoded.len()).any(|window| window == encoded)
}

#[test]
fn the_two_families_are_bundled_font_files_with_their_licences() {
    let bundled: Vec<(&str, u16)> = tokens::FONTS
        .iter()
        .map(|(family, weight, bytes)| {
            assert_eq!(
                &bytes[..4],
                &[0, 1, 0, 0],
                "{family} {weight} is a TrueType file"
            );
            assert!(
                holds_utf16(bytes, family),
                "{family} {weight} names its family"
            );
            (*family, *weight)
        })
        .collect();
    assert_eq!(
        bundled,
        [
            ("Instrument Sans", 400),
            ("Instrument Sans", 500),
            ("Instrument Sans", 600),
            ("Source Code Pro", 400),
            ("Source Code Pro", 500),
        ]
    );
    assert_eq!(tokens::UI_FAMILY, "Instrument Sans");
    assert_eq!(tokens::MONO_FAMILY, "Source Code Pro");
    for licence in [
        "crates/rosm-workbench/fonts/InstrumentSans-OFL.txt",
        "crates/rosm-workbench/fonts/SourceCodePro-OFL.md",
    ] {
        assert!(
            repo_file(licence).contains("SIL Open Font License, Version 1.1"),
            "{licence}"
        );
    }
}

#[test]
fn the_design_package_carries_the_override_note() {
    let readme = repo_file("docs/design/ui-v2/README.md");
    let note = readme.lines().next().unwrap_or_default();
    assert!(note.contains("#142"), "the first line points to spec #142");
    for path in [
        "docs/design/ui-v2/01-implementation-spec.md",
        "docs/design/ui-v2/artboards/V2Workbench.dc.html",
    ] {
        assert!(!repo_file(path).is_empty(), "{path}");
    }
}

#[test]
fn the_graph_follow_up_package_carries_the_owner_overrides() {
    let readme = repo_file("docs/design/graph-followup/README.md");
    let note = readme.lines().next().unwrap_or_default();
    assert!(note.contains("#164"), "the first line points to spec #164");
    for override_ in ["selection strip", "N subscribers", "pinch"] {
        assert!(readme.contains(override_), "the note names {override_:?}");
    }
    assert!(
        !repo_file("docs/design/graph-followup/03-tokens-addendum.json")
            .contains("selection-strip"),
        "the selection-strip tokens are not committed"
    );
    for path in [
        "docs/design/graph-followup/01-graph-view-delta.md",
        "docs/design/graph-followup/artboards/V2Workbench.dc.html",
    ] {
        assert!(!repo_file(path).is_empty(), "{path}");
    }
}

#[test]
fn design_md_states_the_ownership_tag_rule() {
    assert!(repo_file("DESIGN.md").contains("status stays words; ownership gets an outlined tag"));
}

/// Text and the amber and coral roles reach WCAG AA (4.5) on every surface
/// they are painted on, in both palettes; the terminal foregrounds keep 3:1
/// on its background and on `ground` in the light palette too (#356).
#[test]
fn text_on_surface_pairs_meet_wcag_aa_in_both_palettes() {
    for (palette, name) in [(&tokens::DARK, "dark"), (&tokens::LIGHT, "light")] {
        for text in ["text", "text-secondary", "muted", "amber", "coral"] {
            for surface in ["ground", "panel", "raised", "deep"] {
                let ratio = contrast(palette.color(text), palette.color(surface));
                assert!(
                    ratio >= 4.5,
                    "{name}: {text} on {surface}: contrast {ratio:.2}"
                );
            }
        }
    }
    for (slot, value, _) in tokens::LIGHT
        .terminal
        .iter()
        .filter(|(slot, _, _)| !matches!(*slot, "terminal-background" | "terminal-selection"))
    {
        for surface in ["ground", "deep"] {
            let ratio = contrast(*value, tokens::LIGHT.color(surface));
            assert!(
                ratio >= 3.0,
                "light {slot} on {surface}: contrast {ratio:.2}"
            );
        }
    }
}

/// The Scene action links (#260) are `text`, or `muted` while disabled, on
/// their opaque `deep` backing, as are the Scene breadcrumb (`text`) and its
/// generation (`muted`) since #274: WCAG AA for normal text is 4.5.
#[test]
fn the_scene_action_links_meet_wcag_aa_on_their_backing() {
    for name in ["text", "muted"] {
        let ratio = contrast(tokens::color(name), tokens::color("deep"));
        assert!(ratio >= 4.5, "{name} on deep: contrast {ratio:.2}");
    }
}
