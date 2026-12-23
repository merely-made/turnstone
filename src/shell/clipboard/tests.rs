use super::*;

#[test]
fn pasted_lines_suit_the_field_they_go_into() {
    for (text, lines, want) in [
        ("plain", false, "plain"),
        ("two\r\nlines\rand a third", true, "two\nlines\nand a third"),
        ("two\r\n  lines  \n\n", false, "two lines"),
        ("https://example.test/a/long\n  /address?q=1\n", false, "https://example.test/a/long/address?q=1"),
        ("gemini://one.test/\ngemini://two.test/", false, "gemini://one.test/ gemini://two.test/"),
        ("https://example.test/\nsome words", false, "https://example.test/ some words"),
        ("see\nhttps://example.test/", false, "see https://example.test/"),
        ("\r\n\n", false, ""),
    ] {
        assert_eq!(pasted(text, lines), want, "{text:?}");
    }
}
