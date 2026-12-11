use super::*;

const VARIABLE: u8 = 0x83;
const NUMBER: u8 = 0x88;

fn native(body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8; 28];
    bytes[0] = 28;
    bytes[4] = 2;
    bytes[8..12].copy_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(body);
    bytes
}

fn v5(records: &[u8]) -> Vec<u8> {
    let mut body = vec![5, 1, 0, 6, 9];
    body.extend_from_slice(b"DSMT6\0");
    body.push(0);
    body.extend_from_slice(records);
    body.push(END);
    native(&body)
}

fn read(records: &[u8]) -> Option<String> {
    latex(&v5(records), 256)
}

fn glyph(face: u8, character: char) -> Vec<u8> {
    let code = u16::try_from(u32::from(character)).unwrap().to_le_bytes();
    vec![CHAR, 0, face, code[0], code[1]]
}

fn x(character: char) -> Vec<u8> {
    glyph(VARIABLE, character)
}

fn line(items: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![LINE, 0];
    bytes.extend(items.concat());
    bytes.push(END);
    bytes
}

fn null() -> Vec<u8> {
    vec![LINE, 1]
}

fn template(selector: u8, variation: u8, items: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![TMPL, 0, selector, variation, 0];
    bytes.extend(items.concat());
    bytes.push(END);
    bytes
}

fn work(run: impl FnOnce()) -> usize {
    WORK.with(|work| work.set(0));
    run();
    WORK.with(std::cell::Cell::get)
}

#[test]
fn scripts_attach_to_what_comes_before() {
    let sup = template(28, 0, &[null(), line(&[glyph(NUMBER, '2')])]);
    assert_eq!(
        read(&line(&[x('x'), sup.clone()])).as_deref(),
        Some("x^{2}")
    );
    let both = template(29, 0, &[line(&[x('i')]), line(&[glyph(NUMBER, '2')])]);
    assert_eq!(read(&line(&[x('a'), both])).as_deref(), Some("a_{i}^{2}"));
    assert_eq!(read(&line(&[sup])).as_deref(), Some("{}^{2}"));
}

#[test]
fn fractions_roots_and_fences_become_latex() {
    let half = template(
        11,
        0,
        &[line(&[glyph(NUMBER, '1')]), line(&[glyph(NUMBER, '2')])],
    );
    assert_eq!(read(&line(&[half])).as_deref(), Some("\\frac{1}{2}"));
    let slash = template(11, 2, &[line(&[x('a')]), line(&[x('b')])]);
    assert_eq!(read(&line(&[slash])).as_deref(), Some("{a}/{b}"));
    let root = template(10, 1, &[line(&[x('x')]), line(&[glyph(NUMBER, '3')])]);
    assert_eq!(read(&line(&[root])).as_deref(), Some("\\sqrt[3]{x}"));
    let square = template(10, 0, &[line(&[x('x')]), null()]);
    assert_eq!(read(&line(&[square])).as_deref(), Some("\\sqrt{x}"));
    let fence = template(1, 3, &[line(&[x('x')]), glyph(22, '('), glyph(22, ')')]);
    assert_eq!(read(&line(&[fence])).as_deref(), Some("\\left(x\\right)"));
    let open = template(2, 1, &[line(&[x('x')]), glyph(22, '{'), glyph(22, '}')]);
    assert_eq!(read(&line(&[open])).as_deref(), Some("\\left\\{x\\right."));
}

#[test]
fn big_operators_take_their_limits_and_symbol() {
    let sum = template(
        16,
        0x43,
        &[
            line(&[x('i')]),
            line(&[x('i'), glyph(6, '='), glyph(NUMBER, '1')]),
            line(&[x('n')]),
            glyph(22, '\u{2211}'),
        ],
    );
    assert_eq!(read(&line(&[sum])).as_deref(), Some("\\sum_{i=1}^{n}i"));
    let integral = template(
        15,
        1,
        &[line(&[x('f')]), null(), null(), glyph(22, '\u{222B}')],
    );
    assert_eq!(read(&line(&[integral])).as_deref(), Some("\\int f"));
}

#[test]
fn a_matrix_fills_rows_in_order() {
    let mut matrix = vec![MATRIX, 0, 0, 0, 0, 2, 2, 0, 0];
    for cell in ['a', 'b', 'c', 'd'] {
        matrix.extend(line(&[x(cell)]));
    }
    matrix.push(END);
    assert_eq!(
        read(&line(&[matrix])).as_deref(),
        Some("\\begin{matrix}a&b\\\\c&d\\end{matrix}")
    );
}

#[test]
fn faces_choose_functions_text_and_symbols() {
    let function = line(&[glyph(0x82, 's'), glyph(0x82, 'i'), glyph(0x82, 'n'), x('x')]);
    assert_eq!(read(&function).as_deref(), Some("\\sin x"));
    let text = line(&[glyph(0x81, 'i'), glyph(0x81, 'f'), glyph(0x81, '_')]);
    assert_eq!(read(&text).as_deref(), Some("\\text{if\\_}"));
    let greek = line(&[
        glyph(0x84, '\u{3B1}'),
        glyph(0x86, '\u{2264}'),
        glyph(0x85, '\u{3A9}'),
    ]);
    assert_eq!(read(&greek).as_deref(), Some("\\alpha\\leq\\Omega"));
    let spaced = line(&[x('a'), glyph(0x98, '\u{EF04}'), x('b')]);
    assert_eq!(read(&spaced).as_deref(), Some("a\\quad b"));
}

#[test]
fn embellishments_wrap_their_character() {
    let hat = vec![CHAR, 1, VARIABLE, b'x', 0, EMBELL, 0, 9, END];
    assert_eq!(read(&line(&[hat])).as_deref(), Some("\\hat{x}"));
    let prime = vec![CHAR, 1, VARIABLE, b'f', 0, EMBELL, 0, 5, END];
    assert_eq!(read(&line(&[prime])).as_deref(), Some("f'"));
}

#[test]
fn definitions_before_the_equation_are_skipped() {
    let mut records = vec![ENCODING_DEF];
    records.extend_from_slice(b"MTCode\0");
    records.push(FONT_DEF);
    records.push(1);
    records.extend_from_slice(b"Times New Roman\0");
    records.extend([EQN_PREFS, 0, 2, 0x11, 0xF1, 0xF0, 1, 0x2F, 1, 1, 0]);
    records.extend([SIZE, 101, 0x20, 0x01, 11, COLOR, 1, FUTURE, 2, 0xAA, 0xBB]);
    records.extend(line(&[x('y')]));
    assert_eq!(read(&records).as_deref(), Some("y"));
}

#[test]
fn equation_editor_3_objects_read() {
    let body: Vec<u8> = vec![
        3, 1, 1, 3, 0, 10, 1, 3, 41, 1, 0, 1, 0x32, 0x83, b'I', 0, 6, 9, 0, 0, 3, 15, 1, 0, 11, 1,
        0x12, 0x83, b'o', 0, 0x12, 0x83, b'r', 0, 0, 0x11, 0, 0, 10, 1, 0x12, 0x83, b'I', 0, 3, 15,
        1, 0, 11, 1, 0x12, 0x83, b'o', 0, 0x12, 0x83, b'c', 0, 0, 0x11, 0, 0, 0, 0, 0,
    ];
    let (_, _, rest) = parse(&native(&body), 256).unwrap();
    assert_eq!(rest, 0);
    assert_eq!(
        latex(&native(&body), 256).as_deref(),
        Some("{\\hat{I}_{or}}/{I_{oc}}")
    );
}

#[test]
fn what_cannot_be_read_gives_nothing() {
    assert_eq!(read(&line(&[x('\u{E000}')])), None);
    assert_eq!(read(&line(&[x('\u{E}')])), None);
    assert_eq!(read(&[50]), None);
    assert_eq!(read(&[CHAR, 0x20, VARIABLE, END]), None);
    assert_eq!(latex(&native(&[4, 1, 0, 0, 0, 0]), 256), None);
    assert_eq!(latex(&[], 256), None);
    assert_eq!(read(&line(&[])), None);
}

#[test]
fn every_cut_of_an_equation_reads_or_gives_nothing() {
    let sum = template(
        16,
        0x43,
        &[
            line(&[x('i')]),
            line(&[x('k')]),
            line(&[x('n')]),
            glyph(22, '\u{2211}'),
        ],
    );
    let hat = vec![CHAR, 1, VARIABLE, b'x', 0, EMBELL, 8, 0x81, 0x7F, 9, END];
    let full = v5(&line(&[sum, hat, x('q')]));
    assert!(latex(&full, 256).is_some());
    for cut in 0..full.len() {
        let _ = latex(&full[..cut], 256);
        let mut flipped = full.clone();
        flipped[cut] ^= 0xFF;
        let _ = latex(&flipped, 256);
    }
}

#[test]
fn nesting_past_the_depth_limit_gives_nothing() {
    let depth = 100_000;
    let mut records = [LINE, 0].repeat(depth);
    records.extend(x('x'));
    records.extend(vec![END; depth]);
    assert_eq!(read(&records), None);
    let shallow = [[LINE, 0].repeat(100), x('x'), vec![END; 100]].concat();
    assert_eq!(read(&shallow).as_deref(), Some("x"));
}

#[test]
fn output_and_work_grow_linearly() {
    let unit = [
        template(
            1,
            3,
            &[
                line(&[vec![
                    CHAR, 1, VARIABLE, b'x', 0, EMBELL, 0, 9, EMBELL, 0, 17, EMBELL, 0, 13, END,
                ]]),
                glyph(22, '('),
                glyph(22, ')'),
            ],
        ),
        template(28, 0, &[null(), line(&[glyph(0x98, '\u{EF05}')])]),
        glyph(0x84, '\u{3B1}'),
    ]
    .concat();
    let input = |count: usize| v5(&line(&[unit.repeat(count)]));
    let mut costs = Vec::new();
    for count in [1_000, 4_000] {
        let bytes = input(count);
        let mut text = None;
        let cost = work(|| text = latex(&bytes, 256));
        let text = text.unwrap();
        assert!(
            text.len() <= 8 * bytes.len(),
            "{} > 8 * {}",
            text.len(),
            bytes.len()
        );
        costs.push(cost);
    }
    assert!(costs[1] <= 5 * costs[0], "{costs:?}");
    let nested = |depth: usize| {
        let open = template(10, 0, &[]);
        let mut records = Vec::new();
        for _ in 0..depth {
            records.extend_from_slice(&open[..open.len() - 1]);
            records.extend([LINE, 0]);
        }
        records.extend(x('x'));
        for _ in 0..depth {
            records.extend([END, END]);
        }
        v5(&records)
    };
    let small = nested(30);
    let large = nested(120);
    let (small_cost, large_cost) = (
        work(|| assert!(latex(&small, 256).is_some())),
        work(|| assert!(latex(&large, 256).is_some())),
    );
    assert!(large_cost <= 5 * small_cost, "{small_cost} {large_cost}");
}
