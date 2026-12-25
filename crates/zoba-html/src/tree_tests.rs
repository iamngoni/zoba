//! Tests.
use crate::{read::Reading, testing::opened};

#[test]
fn debug_tree() {
    let own = std::fs::read_to_string(std::env::var("PAGE").unwrap()).unwrap();
    let (_site, page) = opened(&own);
    let reading = Reading::begin(&page, None).unwrap();
    fn show(own: &super::Element, deep: usize) {
        eprintln!(
            "{}{} {:?} {:?} paint {} {}",
            "  ".repeat(deep),
            own.tag,
            own.number,
            own.rect,
            own.paint,
            own.style.get("display")
        );
        for kid in &own.kids {
            match kid {
                super::Kid::Element(own) => show(own, deep + 1),
                super::Kid::Text(own) => eprintln!(
                    "{}TEXT {:?} {:?} {:?} {} apart {}",
                    "  ".repeat(deep + 1),
                    String::from_utf16_lossy(&own.shown),
                    own.place,
                    own.slices,
                    own.paint,
                    own.is_apart
                ),
            }
        }
    }
    show(&reading.root, 0);
}
