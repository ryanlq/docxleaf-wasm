use crate::fixture::read;
use crate::fixture::zip;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";
const W15: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const STORE: &str = "{11111111-2222-3333-4444-555555555555}";
const CORE: &str = "{6C3C8BC8-F283-45AE-878A-BAB7291924A1}";

fn docx(body: &str, item: &str) -> String {
    read(&package(body, item, true))
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text
}

fn package(body: &str, item: &str, item_properties: bool) -> Vec<u8> {
    let document = format!(
        r#"<w:document xmlns:w="{W}" xmlns:r="{REL}" xmlns:w14="{W14}" xmlns:w15="{W15}"><w:body>{body}</w:body></w:document>"#
    );
    let core = r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>Core Title</dc:title></cp:coreProperties>"#;
    let root_rels = format!(
        r#"<Relationships xmlns="{PACKAGE_RELS}"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#
    );
    let document_rels = format!(
        r#"<Relationships xmlns="{PACKAGE_RELS}"><Relationship Id="rId9" Type="{REL}/customXml" Target="../customXml/item1.xml"/></Relationships>"#
    );
    let item_rels = format!(
        r#"<Relationships xmlns="{PACKAGE_RELS}"><Relationship Id="rId1" Type="{REL}/customXmlProps" Target="itemProps1.xml"/></Relationships>"#
    );
    let properties = format!(
        r#"<ds:datastoreItem xmlns:ds="http://schemas.openxmlformats.org/officeDocument/2006/customXml" ds:itemID="{STORE}"/>"#
    );
    let types = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>"#;
    let mut entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("docProps/core.xml", core.as_bytes()),
        ("word/document.xml", document.as_bytes()),
        ("word/_rels/document.xml.rels", document_rels.as_bytes()),
        ("customXml/item1.xml", item.as_bytes()),
    ];
    if item_properties {
        entries.push(("customXml/_rels/item1.xml.rels", item_rels.as_bytes()));
        entries.push(("customXml/itemProps1.xml", properties.as_bytes()));
    }
    zip(&entries)
}

const ITEM: &str = r#"<d:data xmlns:d="urn:data"><d:name>Fresh value</d:name><d:lines>one
two</d:lines><d:code>b</d:code><d:empty/><d:when>2026-10-22T15:05:00Z</d:when><d:on>true</d:on><d:off>false</d:off></d:data>"#;

fn binding(store: &str, xpath: &str) -> String {
    format!(
        r#"<w:dataBinding w:prefixMappings="xmlns:d='urn:data' xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:cp='http://schemas.openxmlformats.org/package/2006/metadata/core-properties'" w:xpath="{xpath}" w:storeItemID="{store}"/>"#
    )
}

fn run_control(properties: &str, surface: &str) -> String {
    format!(
        r#"<w:p><w:r><w:t xml:space="preserve">Before </w:t></w:r><w:sdt><w:sdtPr>{properties}</w:sdtPr><w:sdtContent><w:r><w:rPr><w:b/></w:rPr><w:t>{surface}</w:t></w:r><w:r><w:t>more</w:t></w:r></w:sdtContent></w:sdt><w:r><w:t xml:space="preserve"> after</w:t></w:r></w:p>"#
    )
}

#[test]
fn a_bound_text_control_shows_its_stored_value() {
    let body = run_control(
        &(binding(STORE, "/d:data[1]/d:name[1]") + "<w:text/>"),
        "Stale",
    );
    assert_eq!(docx(&body, ITEM), "Before **Fresh value** after\n");
}

#[test]
fn a_control_bound_to_core_properties_shows_them() {
    let body = run_control(
        &(binding(CORE, "/cp:coreProperties[1]/dc:title[1]") + "<w:text/>"),
        "Stale",
    );
    assert_eq!(docx(&body, ITEM), "Before **Core Title** after\n");
}

#[test]
fn a_multiline_control_breaks_its_lines() {
    let body = run_control(
        &(binding(STORE, "/d:data[1]/d:lines[1]") + r#"<w:text w:multiLine="1"/>"#),
        "Stale",
    );
    assert_eq!(docx(&body, ITEM), "Before **one**\\\n**two** after\n");
    let body = run_control(
        &(binding(STORE, "/d:data[1]/d:lines[1]") + "<w:text/>"),
        "Stale",
    );
    assert_eq!(docx(&body, ITEM), "Before **onetwo** after\n");
}

#[test]
fn a_bound_list_shows_the_display_text_of_its_value() {
    let list = r#"<w:dropDownList><w:listItem w:displayText="Alpha" w:value="a"/><w:listItem w:displayText="Beta" w:value="b"/></w:dropDownList>"#;
    let body = run_control(&(binding(STORE, "/d:data[1]/d:code[1]") + list), "Alpha");
    assert_eq!(docx(&body, ITEM), "Before **Beta** after\n");
}

#[test]
fn the_surface_stays_when_the_value_is_empty_or_missing_or_the_control_holds_no_text() {
    for properties in [
        binding(STORE, "/d:data[1]/d:empty[1]") + "<w:text/>",
        binding(STORE, "/d:data[1]/d:missing[1]") + "<w:text/>",
        binding(STORE, "/d:data[1]/d:name[1]") + "<w:picture/>",
        binding(STORE, "/d:data[1]/d:name[1]") + "<w:docPartObj/>",
        binding(STORE, "/d:data[1]/d:when[1]") + "<w:date/>",
        binding(STORE, "/d:data[1]/d:when[1]")
            + r#"<w:date><w:dateFormat w:val="d MMMM yyyy"/><w:lid w:val="de-DE"/></w:date>"#,
    ] {
        assert_eq!(
            docx(&run_control(&properties, "Stale"), ITEM),
            "Before **Stale**more after\n",
            "{properties}"
        );
    }
}

#[test]
fn rich_and_untyped_controls_show_the_value_as_plain_text() {
    for kind in ["", "<w:richText/>"] {
        let properties = binding(STORE, "/d:data[1]/d:name[1]") + kind;
        assert_eq!(
            docx(&run_control(&properties, "Stale"), ITEM),
            "Before **Fresh value** after\n"
        );
    }
}

#[test]
fn a_bound_date_shows_in_its_picture() {
    let date = |format: &str, lid: &str, path: &str| {
        let properties = binding(STORE, path)
            + &format!(r#"<w:date><w:dateFormat w:val="{format}"/>{lid}</w:date>"#);
        docx(&run_control(&properties, "Stale"), ITEM)
    };
    let english = r#"<w:lid w:val="en-AU"/>"#;
    assert_eq!(
        date("dddd, d MMMM yyyy", english, "/d:data[1]/d:when[1]"),
        "Before **Thursday, 22 October 2026** after\n"
    );
    assert_eq!(
        date("h:mm am/pm", "", "/d:data[1]/d:when[1]"),
        "Before **3:05 PM** after\n"
    );
    assert_eq!(
        date(
            "dd.MM.yyyy",
            r#"<w:lid w:val="de-DE"/>"#,
            "/d:data[1]/d:when[1]"
        ),
        "Before **22.10.2026** after\n"
    );
    assert_eq!(
        date("d MMMM yyyy", english, "/d:data[1]/d:code[1]"),
        "Before **b** after\n"
    );
}

#[test]
fn a_bound_check_box_shows_its_state_glyph() {
    let check = |path: &str, states: &str| {
        let properties = binding(STORE, path) + &format!("<w14:checkbox>{states}</w14:checkbox>");
        docx(&run_control(&properties, "Stale"), ITEM)
    };
    assert_eq!(
        check("/d:data[1]/d:on[1]", ""),
        "Before **\u{2612}** after\n"
    );
    assert_eq!(
        check("/d:data[1]/d:off[1]", ""),
        "Before **\u{2610}** after\n"
    );
    assert_eq!(
        check(
            "/d:data[1]/d:on[1]",
            r#"<w14:checkedState w14:val="2714" w14:font="Segoe UI Symbol"/>"#
        ),
        "Before **\u{2714}** after\n"
    );
    assert_eq!(
        check(
            "/d:data[1]/d:on[1]",
            r#"<w14:checkedState w14:val="F0FE" w14:font="Some Private Font"/>"#
        ),
        "Before **\u{2612}** after\n"
    );
    assert_eq!(
        check(
            "/d:data[1]/d:code[1]",
            r#"<w14:uncheckedState w14:val="F06F" w14:font="Wingdings"/>"#
        ),
        "Before **\u{25A1}** after\n"
    );
}

#[test]
fn a_block_control_shows_its_value_once() {
    let body = format!(
        r#"<w:sdt><w:sdtPr>{}<w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Stale one</w:t></w:r></w:p><w:p><w:r><w:t>Stale two</w:t></w:r></w:p></w:sdtContent></w:sdt>"#,
        binding(STORE, "/d:data[1]/d:name[1]")
    );
    assert_eq!(docx(&body, ITEM), "Fresh value\n");
}

#[test]
fn an_empty_bound_control_still_shows_its_value() {
    let body = format!(
        r#"<w:p><w:sdt><w:sdtPr>{}<w:text/></w:sdtPr><w:sdtContent></w:sdtContent></w:sdt></w:p>"#,
        binding(STORE, "/d:data[1]/d:name[1]")
    );
    assert_eq!(docx(&body, ITEM), "Fresh value\n");
}

#[test]
fn a_repeating_section_keeps_its_stored_items() {
    let body = format!(
        r#"<w:sdt><w:sdtPr><w15:repeatingSection/></w:sdtPr><w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        run_control(
            &(binding(STORE, "/d:data[1]/d:name[1]") + "<w:text/>"),
            "Stale"
        )
    );
    assert_eq!(docx(&body, ITEM), "Before **Stale**more after\n");
}

const ITEMS: &str = r#"<d:data xmlns:d="urn:data"><d:items><d:item><d:name>A</d:name><d:subs><d:sub>a1</d:sub><d:sub>a2</d:sub></d:subs></d:item><d:item><d:name>B</d:name><d:subs><d:sub>b1</d:sub></d:subs></d:item><d:item><d:name>C</d:name></d:item></d:items><d:none/></d:data>"#;

fn section_binding(xpath: &str) -> String {
    format!(
        r#"<w15:dataBinding w:prefixMappings="xmlns:d='urn:data'" w:xpath="{xpath}" w:storeItemID="{STORE}"/>"#
    )
}

fn section(xpath: &str, items: &str) -> String {
    format!(
        r#"<w:sdt><w:sdtPr>{}<w15:repeatingSection/></w:sdtPr><w:sdtContent>{items}</w:sdtContent></w:sdt>"#,
        section_binding(xpath)
    )
}

fn item(content: &str) -> String {
    format!(
        r#"<w:sdt><w:sdtPr><w15:repeatingSectionItem/></w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"#
    )
}

fn named(xpath: &str, surface: &str) -> String {
    format!(
        r#"<w:p><w:r><w:t xml:space="preserve">Item: </w:t></w:r><w:sdt><w:sdtPr>{}<w:text/></w:sdtPr><w:sdtContent><w:r><w:t>{surface}</w:t></w:r></w:sdtContent></w:sdt></w:p>"#,
        binding(STORE, xpath)
    )
}

#[test]
fn a_repeating_section_shows_its_first_item_once_per_bound_node() {
    let body = section(
        "/d:data[1]/d:items[1]/d:item",
        &(item(&named("/d:data[1]/d:items[1]/d:item[1]/d:name[1]", "Stale"))
            + &item(&named(
                "/d:data[1]/d:items[1]/d:item[2]/d:name[1]",
                "Second",
            ))),
    );
    assert_eq!(docx(&body, ITEMS), "Item: A\n\nItem: B\n\nItem: C\n");
}

#[test]
fn a_repeating_section_with_no_bound_node_keeps_its_stored_items() {
    for xpath in [
        "/d:data[1]/d:none[1]/d:item",
        "/d:data[1]/d:missing[1]/d:item",
    ] {
        let body = section(
            xpath,
            &item(&named("/d:data[1]/d:items[1]/d:item[1]/d:name[1]", "Stale")),
        );
        assert_eq!(docx(&body, ITEMS), "Item: Stale\n", "{xpath}");
    }
}

#[test]
fn repeating_rows_follow_the_bound_nodes() {
    let cell = |xpath: &str| {
        format!(
            r#"<w:tc><w:sdt><w:sdtPr>{}<w:text/></w:sdtPr><w:sdtContent><w:p><w:r><w:t>Stale</w:t></w:r></w:p></w:sdtContent></w:sdt></w:tc>"#,
            binding(STORE, xpath)
        )
    };
    let row = format!(
        "<w:tr>{}</w:tr>",
        cell("/d:data[1]/d:items[1]/d:item[1]/d:name[1]")
    );
    let body = format!(
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Name</w:t></w:r></w:p></w:tc></w:tr>{}</w:tbl>"#,
        section("/d:data[1]/d:items[1]/d:item[1]", &item(&row))
    );
    assert_eq!(
        docx(&body, ITEMS),
        "| Name |\n| --- |\n| A |\n| B |\n| C |\n"
    );
}

#[test]
fn a_bound_control_around_rows_keeps_the_stored_rows() {
    let body = format!(
        r#"<w:tbl><w:sdt><w:sdtPr>{}<w:text/></w:sdtPr><w:sdtContent><w:tr><w:tc><w:p><w:r><w:t>Stored</w:t></w:r></w:p></w:tc></w:tr></w:sdtContent></w:sdt></w:tbl>"#,
        binding(STORE, "/d:data[1]/d:name[1]")
    );
    assert_eq!(docx(&body, ITEM), "| Stored |\n| --- |\n");
}

#[test]
fn nested_repeating_sections_follow_their_own_item() {
    let inner = section(
        "/d:data[1]/d:items[1]/d:item[1]/d:subs[1]/d:sub",
        &item(&named(
            "/d:data[1]/d:items[1]/d:item[1]/d:subs[1]/d:sub[1]",
            "Stale",
        )),
    );
    let body = section(
        "/d:data[1]/d:items[1]/d:item",
        &item(&(named("/d:data[1]/d:items[1]/d:item[1]/d:name[1]", "Stale") + &inner)),
    );
    assert_eq!(
        docx(&body, ITEMS),
        "Item: A\n\nItem: a1\n\nItem: a2\n\nItem: B\n\nItem: b1\n\nItem: C\n\nItem: Stale\n"
    );
}

#[test]
fn repeated_items_stay_within_the_size_of_the_input() {
    let text = "x".repeat(64 * 1024);
    let template = item(&format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"));
    let few = format!(
        r#"<d:data xmlns:d="urn:data"><d:items>{}</d:items></d:data>"#,
        "<d:item/>".repeat(3)
    );
    let body = section("/d:data[1]/d:items[1]/d:item", &template);
    assert_eq!(docx(&body, &few).matches(&text).count(), 3);
    for items in [4096, 16384] {
        let data = format!(
            r#"<d:data xmlns:d="urn:data"><d:items>{}</d:items></d:data>"#,
            "<d:item/>".repeat(items)
        );
        let body = body.repeat(4);
        let input = body.len() + data.len();
        let shown = docx(&body, &data);
        assert!(
            shown.len() < 6 * input + (1 << 20),
            "{items}: {} of {input}",
            shown.len()
        );
        assert!(shown.matches(&text).count() >= 4);
    }
}

#[test]
fn sections_past_the_budget_stay_linear() {
    for size in [8, 4096] {
        let template = item(&format!(
            "<w:p><w:r><w:t>{}</w:t></w:r></w:p>",
            "x".repeat(size)
        ));
        let work = |sections: usize| {
            let data = format!(
                r#"<d:data xmlns:d="urn:data"><d:items>{}</d:items></d:data>"#,
                "<d:item/>".repeat(sections * 64)
            );
            let body = section("/d:data[1]/d:items[1]/d:item", &template).repeat(sections);
            let before = crate::binding::work();
            docx(&body, &data);
            crate::binding::work() - before
        };
        let small = work(256);
        let large = work(1024);
        assert!(large <= 5 * small + 1024, "{size}: {small} -> {large}");
    }
}

#[test]
fn many_controls_bound_to_a_large_store_stay_linear() {
    let entries = 20_000;
    let item = format!(
        r#"<d:data xmlns:d="urn:data">{}</d:data>"#,
        (0..entries)
            .map(|index| format!("<d:v>v{index}</d:v>"))
            .collect::<String>()
    );
    let body: String = (1..=entries)
        .map(|index| {
            run_control(
                &(binding(STORE, &format!("/d:data[1]/d:v[{index}]")) + "<w:text/>"),
                "Stale",
            )
        })
        .collect();
    let text = docx(&body, &item);
    assert!(text.contains(&format!("**v{}**", entries - 1)));
    assert!(!text.contains("Stale"));
}

#[test]
fn a_store_without_properties_still_serves_unnamed_bindings() {
    let body = run_control(
        &(binding("", "/d:data[1]/d:name[1]") + "<w:text/>"),
        "Stale",
    );
    let text = read(&package(&body, ITEM, false))
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text;
    assert!(text.contains("**Fresh value**"), "{text}");
    let named = run_control(
        &(binding(STORE, "/d:data[1]/d:name[1]") + "<w:text/>"),
        "Stale",
    );
    let text = read(&package(&named, ITEM, false))
        .unwrap()
        .to_markdown(crate::options::RenderFlags::default())
        .text;
    assert!(text.contains("Fresh value"), "{text}");
}

#[test]
fn bound_values_shown_stay_within_the_size_of_the_input() {
    let value = "x".repeat(64 * 1024);
    let item = format!(r#"<d:data xmlns:d="urn:data"><d:v>{value}</d:v></d:data>"#);
    let control = run_control(&(binding(STORE, "/d:data[1]/d:v[1]") + "<w:text/>"), "s");
    let few = docx(&control.repeat(2), &item);
    assert_eq!(few.matches(&value).count(), 2);
    for controls in [256, 1024] {
        let body = control.repeat(controls);
        let input = body.len() + item.len();
        let text = docx(&body, &item);
        assert!(
            text.len() < 6 * input + (1 << 20),
            "{controls}: {} of {input}",
            text.len()
        );
        assert!(text.matches(&value).count() < controls / 2);
        assert!(text.contains("**s**"));
    }
}
