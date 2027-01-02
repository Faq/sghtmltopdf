//! E2E tests for `--wkhtmltopdf-table-widths`, which shares the width of an auto-layout table
//! among its columns as wkhtmltopdf does.
//!
//! The expected columns are where wkhtmltopdf 0.12.6 (with patched Qt) puts them for the same
//! markup and font, and where Chrome 159 puts them for the default. wkhtmltopdf measures text
//! in whole px, so its columns are up to about 3px away even in a table where every cell fits
//! on one line. The PDFs are written uncompressed: every cell has a background, so its
//! rectangle (`x y width height re`, then `f`) can be read back in CSS px.

use std::path::PathBuf;
use std::rc::Rc;

use sghtmltopdf::engine::{Engine, EngineOptions, FontSpec, Mode, TocHeading};
use sghtmltopdf::sink::MemorySink;

const FONT_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fonts/DejaVuSans.ttf");

/// How far a column may be from where wkhtmltopdf puts it, in px.
const TOLERANCE: f32 = 3.1;

const CSS: &str = "body { margin: 0; font-size: 14px; line-height: 20px } \
    table { width: 640px; border-collapse: separate; border-spacing: 0 } \
    th, td { padding: 0; text-align: left; font-weight: normal; vertical-align: top } \
    .t th, .t td { background: #9cf }";

const FITS: &str = "Pump service";
const LONG: &str = "Pump service with filter change";
const LONGER: &str = "Pump service with filter change and pressure test";
const LONGEST: &str = "Pump service with filter change, pressure test and a written report \
    for the customer";

const HEADINGS: [&str; 7] = [
    "Code",
    "Description",
    "Unit",
    "Price per unit",
    "Quantity",
    "Number of visits",
    "Total without tax",
];

/// A `<table class="t">` of `rows`, each cell given as its attributes and its text.
fn table_of(attributes: &str, rows: &[Vec<(&str, &str)>]) -> String {
    let rows: String = rows
        .iter()
        .map(|cells| {
            let cells: String = cells
                .iter()
                .map(|(attributes, text)| format!("<td {attributes}>{text}</td>"))
                .collect();
            format!("<tr>{cells}</tr>")
        })
        .collect();
    format!(r#"<table class="t" {attributes}>{rows}</table>"#)
}

/// The price list with `description` as its one long text.
fn price_list(description: &str) -> String {
    price_list_of("", description)
}

fn price_list_of(attributes: &str, description: &str) -> String {
    let plain = |texts: [&'static str; 7]| texts.map(|text| ("", text)).to_vec();
    let mut row = plain(["A1", "", "U1", "P1", "Q1", "V1", "T1"]);
    row[1].1 = description;
    table_of(attributes, &[plain(HEADINGS), row])
}

fn document(body: &str) -> String {
    format!("<!DOCTYPE html><html><head><style>{CSS}</style></head><body>{body}</body></html>")
}

/// The rectangles filled in the PDF of a document, each as `[x, y, width, height]`.
fn filled(
    html: &str,
    wkhtmltopdf_table_widths: bool,
    configure: impl FnOnce(&mut EngineOptions),
) -> Vec<[f32; 4]> {
    let mut options = EngineOptions::default();
    options.fonts = vec![FontSpec {
        path: PathBuf::from(FONT_PATH),
        index: 0,
    }];
    options.disable_system_fonts = true;
    options.output.compress = false;
    options.wkhtmltopdf_table_widths = wkhtmltopdf_table_widths;
    configure(&mut options);
    let mut engine = Engine::new(options, MemorySink::new());
    engine.feed(html.as_bytes()).unwrap();
    let pdf: String = engine
        .finish()
        .unwrap()
        .iter()
        .map(|&b| b as char)
        .collect();
    let lines: Vec<&str> = pdf.lines().collect();
    lines
        .windows(2)
        .filter(|pair| pair[0].ends_with(" re") && pair[1] == "f")
        .map(|pair| {
            let numbers: Vec<f32> = pair[0]
                .split_whitespace()
                .take(4)
                .map(|n| n.parse().unwrap())
                .collect();
            numbers.try_into().unwrap()
        })
        .collect()
}

/// The widths of the last `columns` cells drawn: those of the last row of the last table.
fn last_row(filled: &[[f32; 4]], columns: usize) -> Vec<f32> {
    filled[filled.len() - columns..]
        .iter()
        .map(|cell| cell[2])
        .collect()
}

/// The column widths of the one table in `body`.
fn widths(body: &str, columns: usize, wkhtmltopdf_table_widths: bool) -> Vec<f32> {
    let filled = filled(&document(body), wkhtmltopdf_table_widths, |_| {});
    last_row(&filled, columns)
}

/// Where the columns after the description start, from the left edge of the table.
fn starts(widths: &[f32]) -> Vec<f32> {
    (2..widths.len())
        .map(|column| widths[..column].iter().sum())
        .collect()
}

fn largest_gap(actual: &[f32], expected: &[f32]) -> f32 {
    assert_eq!(actual.len(), expected.len(), "{actual:?}");
    actual
        .iter()
        .zip(expected)
        .map(|(a, e)| (a - e).abs())
        .fold(0.0, f32::max)
}

fn assert_near(actual: &[f32], expected: &[f32], tolerance: f32) {
    assert!(
        largest_gap(actual, expected) <= tolerance,
        "{actual:?} instead of {expected:?}"
    );
}

/// The columns of `price_list(LONGEST)` with and without the option.
fn assert_widths_of_the_longest(widths: &[f32], wkhtmltopdf_table_widths: bool) {
    let (expected, tolerance): (_, f32) = if wkhtmltopdf_table_widths {
        ([390.1, 418.1, 471.1, 531.1, 587.2], TOLERANCE)
    } else {
        ([331.0, 359.5, 418.8, 479.3, 560.3], 0.1)
    };
    assert_near(&starts(widths), &expected, tolerance);
}

#[test]
fn the_columns_are_where_wkhtmltopdf_puts_them() {
    for (description, wkhtmltopdf) in [
        (FITS, [153.0, 186.1, 295.1, 366.1, 500.1]),
        (LONG, [246.1, 274.1, 361.1, 421.1, 528.1]),
        (LONGER, [312.1, 340.1, 412.1, 472.1, 554.2]),
        (LONGEST, [390.1, 418.1, 471.1, 531.1, 587.2]),
    ] {
        let widths = widths(&price_list(description), 7, true);
        assert_near(&starts(&widths), &wkhtmltopdf, TOLERANCE);
    }
}

#[test]
fn without_the_option_the_columns_are_where_chrome_puts_them() {
    for (description, unit) in [
        (FITS, 153.0),
        (LONG, 243.6),
        (LONGER, 290.0),
        (LONGEST, 331.0),
    ] {
        let widths = widths(&price_list(description), 7, false);
        assert_near(&starts(&widths)[..1], &[unit], 0.1);
    }
    assert_widths_of_the_longest(&widths(&price_list(LONGEST), 7, false), false);
}

#[test]
fn a_table_whose_cells_all_fit_on_one_line_does_not_change() {
    let table = price_list(FITS);
    assert_eq!(widths(&table, 7, true), widths(&table, 7, false));
}

#[test]
fn no_column_is_narrower_than_its_longest_word_and_the_table_keeps_its_width() {
    let at = |width: f32| {
        let table = price_list_of(&format!(r#"style="width: {width}px""#), LONGEST);
        widths(&table, 7, true)
    };
    // Every column of a table that is too narrow for them is as wide as its longest word.
    let longest_words = at(1.0);
    let narrowest: f32 = longest_words.iter().sum();
    for width in [narrowest + 1.0, 450.0, 500.0, 640.0, 800.0, 1000.0] {
        let widths = at(width);
        assert_near(&[widths.iter().sum()], &[width], 0.05);
        for (width, word) in widths.iter().zip(&longest_words) {
            assert!(width + 0.01 >= *word, "{widths:?} under {longest_words:?}");
        }
    }
}

#[test]
fn the_columns_beside_one_with_a_width_share_what_it_leaves() {
    // As in wkhtmltopdf, a column with a width takes it first. The others are then those of a
    // table without that column.
    let texts = ["Code", LONGEST, "Price per unit", "Total without tax"];
    let plain: Vec<(&str, &str)> = texts.iter().map(|text| ("", *text)).collect();
    let rest = |width: &str, wkhtmltopdf_table_widths| {
        let table = table_of(
            &format!(r#"style="width: {width}""#),
            std::slice::from_ref(&plain),
        );
        widths(&table, 4, wkhtmltopdf_table_widths)
    };
    for (attributes, taken) in [
        (r#"style="width: 100px""#, 100.0),
        (r#"style="width: 25%""#, 160.0),
    ] {
        let mut cells = vec![(attributes, "No")];
        cells.extend(&plain);
        let widths = widths(&table_of("", &[cells]), 5, true);
        assert_near(&widths[..1], &[taken], 0.05);
        assert_near(
            &widths[1..],
            &rest(&format!("{}px", 640.0 - taken), true),
            0.05,
        );
    }

    let mut cells = vec![("", "No")];
    cells.extend(&plain);
    let with_col = table_of("", &[cells]).replacen("<tr>", r#"<col style="width: 100px"><tr>"#, 1);
    let widths = widths(&with_col, 5, true);
    assert_near(&widths[..1], &[100.0], 0.05);
    assert_near(&widths[1..], &rest("540px", true), 0.05);

    // The rule does make a difference here.
    assert!(largest_gap(&rest("540px", true), &rest("540px", false)) > 10.0);
}

#[test]
fn a_fixed_layout_table_does_not_change() {
    let table = price_list_of(r#"style="table-layout: fixed""#, LONGEST);
    assert_near(&widths(&table, 7, true), &[640.0 / 7.0; 7], 0.05);
}

#[test]
fn it_applies_to_tables_inside_other_boxes() {
    let table = price_list(LONGEST);
    for body in [
        format!("<table><tr><td>{table}</td></tr></table>"),
        format!("<table><caption>{table}</caption><tr><td>x</td></tr></table>"),
        format!(r#"<div style="display: flex; width: 640px">{table}</div>"#),
        format!(r#"<div style="display: grid; width: 640px">{table}</div>"#),
        format!(r#"<p>A <span style="display: inline-block">{table}</span></p>"#),
        format!(r#"<div style="float: left">{table}</div>"#),
        format!(r#"<div style="position: absolute">{table}</div>"#),
    ] {
        assert_widths_of_the_longest(&widths(&body, 7, true), true);
        assert_widths_of_the_longest(&widths(&body, 7, false), false);
    }
}

#[test]
fn a_flex_item_is_as_tall_as_the_rows_of_its_table() {
    // The item is measured before it is laid out. With the option, "Price per unit" takes three
    // lines instead of two, so measuring with the other rule would leave the item a line short.
    for (before, after) in [("", ""), (r#"<p><span style="display: inline-block">"#, "")] {
        let body = format!(
            r#"{before}<div style="display: flex; width: 640px; background: #fc9"><div>{}</div></div>{after}"#,
            price_list(LONGEST)
        );
        for (wkhtmltopdf_table_widths, lines) in [(true, 3.0 + 2.0), (false, 2.0 + 2.0)] {
            let filled = filled(&document(&body), wkhtmltopdf_table_widths, |_| {});
            assert_near(&[filled[0][3]], &[lines * 20.0], 0.05);
        }
    }
}

#[test]
fn it_applies_in_streaming_mode() {
    for wkhtmltopdf_table_widths in [true, false] {
        let filled = filled(
            &document(&price_list(LONGEST)),
            wkhtmltopdf_table_widths,
            |options| options.mode = Mode::Streaming,
        );
        assert_widths_of_the_longest(&last_row(&filled, 7), wkhtmltopdf_table_widths);
    }
}

#[test]
fn it_applies_to_the_cover_the_toc_and_the_header_and_footer() {
    type Place = fn(&mut EngineOptions, String);
    let places: [Place; 4] = [
        |options, html| options.cover_html = Some(html),
        |options, html| {
            options.toc.enabled = true;
            options.toc.build_html = Rc::new(move |_: &[TocHeading]| html.clone());
        },
        |options, html| options.header_footer_html.header = Some(html),
        |options, html| options.header_footer_html.footer = Some(html),
    ];
    for place in places {
        for (mode, load_images) in [
            (Mode::Batch, true),
            (Mode::Batch, false),
            (Mode::Streaming, true),
        ] {
            for wkhtmltopdf_table_widths in [true, false] {
                let filled = filled(
                    &document("<h1>Body</h1>"),
                    wkhtmltopdf_table_widths,
                    |options| {
                        options.mode = mode;
                        options.content.load_images = load_images;
                        options.header_footer_html.placeholders.page_token = "[page]".to_string();
                        options.header_footer_html.placeholders.total_pages_token =
                            "[topage]".to_string();
                        place(options, document(&price_list(LONGEST)));
                    },
                );
                assert_widths_of_the_longest(&last_row(&filled, 7), wkhtmltopdf_table_widths);
            }
        }
    }
}
