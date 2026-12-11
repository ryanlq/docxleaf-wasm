use super::*;
use crate::fixture::parse_xml as parse;
use crate::limits::Limits;

const OPEN: &str =
    r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math">"#;

fn runs(body: &str) -> String {
    let mut out = String::new();
    let mut rest = body;
    while let Some(start) = rest.find('‹') {
        let before = rest.get(..start).unwrap_or_default();
        out.push_str(before);
        let after = rest.get(start + '‹'.len_utf8()..).unwrap_or_default();
        let end = after.find('›').unwrap_or(after.len());
        let text = after.get(..end).unwrap_or_default();
        out.push_str(&format!("<m:r><m:t>{text}</m:t></m:r>"));
        rest = after.get(end + '›'.len_utf8()..).unwrap_or_default();
    }
    out.push_str(rest);
    out
}

fn latex(body: &str) -> String {
    let xml = format!("{OPEN}{}</m:oMath>", runs(body));
    inline(parse(xml.as_bytes(), &Limits::default()).unwrap().root())
}

#[test]
fn superscript() {
    let body = r#"<m:sSup><m:e>‹x›</m:e><m:sup>‹2›</m:sup></m:sSup>"#;
    assert_eq!(latex(body), r#"x^{2}"#);
}

#[test]
fn a_wide_base_is_grouped() {
    let body = r#"<m:sSup><m:e>‹ab›</m:e><m:sup>‹2›</m:sup></m:sSup>"#;
    assert_eq!(latex(body), r#"{ab}^{2}"#);
}

#[test]
fn subscript() {
    let body = r#"<m:sSub><m:e>‹x›</m:e><m:sub>‹i›</m:sub></m:sSub>"#;
    assert_eq!(latex(body), r#"x_{i}"#);
}

#[test]
fn sub_and_superscript() {
    let body = r#"<m:sSubSup><m:e>‹x›</m:e><m:sub>‹i›</m:sub><m:sup>‹2›</m:sup></m:sSubSup>"#;
    assert_eq!(latex(body), r#"x_{i}^{2}"#);
}

#[test]
fn pre_script() {
    let body = r#"<m:sPre><m:sub>‹a›</m:sub><m:sup>‹b›</m:sup><m:e>‹X›</m:e></m:sPre>"#;
    assert_eq!(latex(body), r#"{}_{a}^{b}{X}"#);
}

#[test]
fn fraction() {
    let body = r#"<m:f><m:num>‹a›</m:num><m:den>‹b›</m:den></m:f>"#;
    assert_eq!(latex(body), r#"\frac{a}{b}"#);
}

#[test]
fn linear_fraction() {
    let body =
        r#"<m:f><m:fPr><m:type m:val="lin"/></m:fPr><m:num>‹a›</m:num><m:den>‹b›</m:den></m:f>"#;
    assert_eq!(latex(body), r#"{a}/{b}"#);
}

#[test]
fn fraction_without_bar() {
    let body =
        r#"<m:f><m:fPr><m:type m:val="noBar"/></m:fPr><m:num>‹n›</m:num><m:den>‹k›</m:den></m:f>"#;
    assert_eq!(latex(body), r#"\genfrac{}{}{0pt}{}{n}{k}"#);
}

#[test]
fn skewed_fraction() {
    let body =
        r#"<m:f><m:fPr><m:type m:val="skw"/></m:fPr><m:num>‹a›</m:num><m:den>‹b›</m:den></m:f>"#;
    assert_eq!(latex(body), r#"\frac{a}{b}"#);
}

#[test]
fn square_root() {
    let body = r#"<m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>‹x›</m:e></m:rad>"#;
    assert_eq!(latex(body), r#"\sqrt{x}"#);
}

#[test]
fn root_with_degree() {
    let body = r#"<m:rad><m:deg>‹3›</m:deg><m:e>‹x›</m:e></m:rad>"#;
    assert_eq!(latex(body), r#"\sqrt[3]{x}"#);
}

#[test]
fn root_with_empty_degree() {
    let body = r#"<m:rad><m:deg/><m:e>‹x›</m:e></m:rad>"#;
    assert_eq!(latex(body), r#"\sqrt{x}"#);
}

#[test]
fn sum_with_limits() {
    let body = r#"<m:nary><m:naryPr><m:chr m:val="∑"/></m:naryPr><m:sub>‹i=1›</m:sub><m:sup>‹n›</m:sup><m:e>‹i›</m:e></m:nary>"#;
    assert_eq!(latex(body), r#"\sum_{i=1}^{n}{i}"#);
}

#[test]
fn integral_is_the_default() {
    let body = r#"<m:nary><m:sub>‹0›</m:sub><m:sup>‹1›</m:sup><m:e>‹f›</m:e></m:nary>"#;
    assert_eq!(latex(body), r#"\int_{0}^{1}{f}"#);
}

#[test]
fn hidden_limits_are_dropped() {
    let body = r#"<m:nary><m:naryPr><m:chr m:val="∏"/><m:subHide m:val="1"/><m:supHide/></m:naryPr><m:sub>‹i›</m:sub><m:sup>‹n›</m:sup><m:e>‹a›</m:e></m:nary>"#;
    assert_eq!(latex(body), r#"\prod{a}"#);
}

#[test]
fn union_operator() {
    let body = r#"<m:nary><m:naryPr><m:chr m:val="⋃"/></m:naryPr><m:sub>‹i›</m:sub><m:sup/><m:e>‹A›</m:e></m:nary>"#;
    assert_eq!(latex(body), r#"\bigcup_{i}{A}"#);
}

#[test]
fn default_delimiters() {
    let body = r#"<m:d><m:e>‹x›</m:e></m:d>"#;
    assert_eq!(latex(body), r#"\left(x\right)"#);
}

#[test]
fn brackets_and_separator() {
    let body = r#"<m:d><m:dPr><m:begChr m:val="["/><m:endChr m:val="]"/><m:sepChr m:val=","/></m:dPr><m:e>‹a›</m:e><m:e>‹b›</m:e></m:d>"#;
    assert_eq!(latex(body), r#"\left[a\middle,b\right]"#);
}

#[test]
fn default_separator() {
    let body = r#"<m:d><m:e>‹a›</m:e><m:e>‹b›</m:e></m:d>"#;
    assert_eq!(latex(body), r#"\left(a\middle|b\right)"#);
}

#[test]
fn empty_delimiter_is_a_dot() {
    let body =
        r#"<m:d><m:dPr><m:begChr m:val="{"/><m:endChr m:val=""/></m:dPr><m:e>‹x›</m:e></m:d>"#;
    assert_eq!(latex(body), r#"\left\{x\right."#);
}

#[test]
fn matrix() {
    let body = r#"<m:m><m:mr><m:e>‹a›</m:e><m:e>‹b›</m:e></m:mr><m:mr><m:e>‹c›</m:e><m:e>‹d›</m:e></m:mr></m:m>"#;
    assert_eq!(latex(body), r#"\begin{matrix} a & b \\ c & d \end{matrix}"#);
}

#[test]
fn equation_array_aligns_rows_without_marks() {
    let body = r#"<m:eqArr><m:e>‹x=1›</m:e><m:e>‹y=2›</m:e></m:eqArr>"#;
    assert_eq!(latex(body), r#"\begin{aligned} &x=1 \\ &y=2 \end{aligned}"#);
}

#[test]
fn equation_array_keeps_its_marks() {
    let body = r#"<m:eqArr><m:e>‹x&amp;=1›</m:e><m:e>‹y&amp;=2›</m:e></m:eqArr>"#;
    assert_eq!(latex(body), r#"\begin{aligned} x&=1 \\ y&=2 \end{aligned}"#);
}

#[test]
fn known_function() {
    let body = r#"<m:func><m:fName>‹sin›</m:fName><m:e>‹x›</m:e></m:func>"#;
    assert_eq!(latex(body), r#"\sin{x}"#);
}

#[test]
fn unknown_function() {
    let body = r#"<m:func><m:fName>‹sgn›</m:fName><m:e>‹x›</m:e></m:func>"#;
    assert_eq!(latex(body), r#"\operatorname{sgn}{x}"#);
}

#[test]
fn accent_defaults_to_a_hat() {
    let body = r#"<m:acc><m:e>‹x›</m:e></m:acc>"#;
    assert_eq!(latex(body), r#"\hat{x}"#);
}

#[test]
fn vector_accent() {
    let body = r#"<m:acc><m:accPr><m:chr m:val="⃗"/></m:accPr><m:e>‹v›</m:e></m:acc>"#;
    assert_eq!(latex(body), r#"\vec{v}"#);
}

#[test]
fn tilde_accent() {
    let body = r#"<m:acc><m:accPr><m:chr m:val="~"/></m:accPr><m:e>‹n›</m:e></m:acc>"#;
    assert_eq!(latex(body), r#"\tilde{n}"#);
}

#[test]
fn overbar() {
    let body = r#"<m:bar><m:barPr><m:pos m:val="top"/></m:barPr><m:e>‹x›</m:e></m:bar>"#;
    assert_eq!(latex(body), r#"\overline{x}"#);
}

#[test]
fn underbar() {
    let body = r#"<m:bar><m:barPr><m:pos m:val="bot"/></m:barPr><m:e>‹x›</m:e></m:bar>"#;
    assert_eq!(latex(body), r#"\underline{x}"#);
}

#[test]
fn lower_limit() {
    let body = r#"<m:limLow><m:e>‹x›</m:e><m:lim>‹k›</m:lim></m:limLow>"#;
    assert_eq!(latex(body), r#"\underset{k}{x}"#);
}

#[test]
fn upper_limit() {
    let body = r#"<m:limUpp><m:e>‹x›</m:e><m:lim>‹k›</m:lim></m:limUpp>"#;
    assert_eq!(latex(body), r#"\overset{k}{x}"#);
}

#[test]
fn limit_of_a_function() {
    let body = r#"<m:limLow><m:e>‹lim›</m:e><m:lim>‹x→0›</m:lim></m:limLow>"#;
    assert_eq!(latex(body), r#"\lim_{x\rightarrow0}"#);
}

#[test]
fn underbrace() {
    let body = r#"<m:groupChr><m:groupChrPr><m:chr m:val="⏟"/></m:groupChrPr><m:e>‹abc›</m:e></m:groupChr>"#;
    assert_eq!(latex(body), r#"\underbrace{abc}"#);
}

#[test]
fn overbrace() {
    let body = r#"<m:groupChr><m:groupChrPr><m:chr m:val="⏞"/><m:pos m:val="top"/></m:groupChrPr><m:e>‹abc›</m:e></m:groupChr>"#;
    assert_eq!(latex(body), r#"\overbrace{abc}"#);
}

#[test]
fn other_group_character() {
    let body = r#"<m:groupChr><m:groupChrPr><m:chr m:val="→"/></m:groupChrPr><m:e>‹ab›</m:e></m:groupChr>"#;
    assert_eq!(latex(body), r#"\underset{\rightarrow}{ab}"#);
}

#[test]
fn box_shows_its_content() {
    let body = r#"<m:box><m:e>‹x›</m:e></m:box>"#;
    assert_eq!(latex(body), r#"x"#);
}

#[test]
fn border_box_shows_its_content() {
    let body = r#"<m:borderBox><m:e>‹x›</m:e></m:borderBox>"#;
    assert_eq!(latex(body), r#"x"#);
}

#[test]
fn phantom_shows_its_content() {
    let body = r#"<m:phant><m:e>‹x›</m:e></m:phant>"#;
    assert_eq!(latex(body), r#"x"#);
}

#[test]
fn unknown_elements_show_their_children() {
    let body = r#"<m:other><m:e>‹x›</m:e></m:other>"#;
    assert_eq!(latex(body), r#"x"#);
}

#[test]
fn greek_and_operators() {
    let body = r#"‹α±β≤γ›"#;
    assert_eq!(latex(body), r#"\alpha\pm\beta\leq\gamma"#);
}

#[test]
fn a_command_before_a_brace_needs_no_space() {
    let body = r#"<m:sSup><m:e>‹α›</m:e><m:sup>‹2›</m:sup></m:sSup>"#;
    assert_eq!(latex(body), r#"\alpha^{2}"#);
}

#[test]
fn latex_specials_are_escaped() {
    let body = r#"<m:r><m:t>a#b$c%d&amp;e_f{g}h~i^j\k</m:t></m:r>"#;
    assert_eq!(
        latex(body),
        r#"a\#b\$c\%d\&e\_f\{g\}h\textasciitilde{}i\textasciicircum{}j\backslash k"#
    );
}

#[test]
fn a_normal_word_is_text() {
    let body = r#"<m:r><m:rPr><m:nor/></m:rPr><m:t>if</m:t></m:r>"#;
    assert_eq!(latex(body), r#"\text{if}"#);
}

#[test]
fn a_plain_word_is_text() {
    let body = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>rate</m:t></m:r>"#;
    assert_eq!(latex(body), r#"\text{rate}"#);
}

#[test]
fn a_plain_function_name_is_a_command() {
    let body = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>cos</m:t></m:r>"#;
    assert_eq!(latex(body), r#"\cos"#);
}

#[test]
fn a_plain_letter_is_not_text() {
    let body = r#"<m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>x</m:t></m:r>"#;
    assert_eq!(latex(body), r#"x"#);
}

#[test]
fn operator_names_escape_specials() {
    let body = r#"<m:func><m:fName><m:r><m:t>a_b</m:t></m:r></m:fName><m:e/></m:func>"#;
    assert_eq!(latex(body), r#"\operatorname{a\_b}{}"#);
}

#[test]
fn deleted_runs_are_skipped() {
    let body = r#"<w:del xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:r><w:t>gone</w:t></w:r></w:del>‹kept›"#;
    assert_eq!(latex(body), r#"kept"#);
}

#[test]
fn an_empty_equation_is_empty() {
    let body = r#"<m:sSup><m:e/><m:sup/></m:sSup>"#;
    assert_eq!(latex(body), r#"{}^{}"#);
}

#[test]
fn display_lines_are_joined() {
    let xml = r#"<m:oMathPara xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath><m:oMath/><m:oMath><m:r><m:t>b</m:t></m:r></m:oMath></m:oMathPara>"#;

    assert_eq!(
        display(parse(xml.as_bytes(), &Limits::default()).unwrap().root()),
        "a \\\\ b"
    );
}

#[test]
fn deep_nesting_translates_in_linear_output() {
    let depth = 200;
    let mut body = String::from("<m:r><m:t>x</m:t></m:r>");
    for _ in 0..depth {
        body = format!("<m:sSup><m:e>{body}</m:e><m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup>");
    }
    let xml = format!("{OPEN}{body}</m:oMath>");
    let limits = Limits {
        max_depth: 4096,
        ..Limits::default()
    };

    let tree = parse(xml.as_bytes(), &limits).unwrap();

    assert!(inline(tree.root()).len() < xml.len());
}

#[test]
fn equation_array_aligns_only_on_marks_at_its_own_level() {
    let body = r#"<m:eqArr><m:e><m:f><m:num>‹a&amp;b›</m:num><m:den>‹c›</m:den></m:f>‹=1›</m:e><m:e>‹y&amp;=2›</m:e></m:eqArr>"#;
    assert_eq!(
        latex(body),
        r#"\begin{aligned} &\frac{a\&b}{c}=1 \\ y&=2 \end{aligned}"#
    );
}
