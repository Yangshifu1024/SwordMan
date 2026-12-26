use crate::quests::{Chapter, Quest::*, Quests, Stage};
use crate::scene::City::{Chixia, Qingmo};

#[test]
fn display_order_and_extra_rows_never_reassign_legacy_quests_or_mutes() {
    let old = r#"{"active":{"Cargo":2,"Letter":1},"tracked":"Cargo","chixia_muted":true}"#;
    let mut book: Quests = serde_json::from_str(old).unwrap();
    let rows = Chapter(&[Wolves, Caravan, Cargo, Pine, Reed, Gorge, Letter, Cart]);
    let reordered = Chapter(&[Cart, Letter, Pine, Wolves, Reed, Caravan, Gorge, Cargo]);
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[2], reordered[7]);
    assert_eq!(rows[6], reordered[1]);
    for chapter in [rows, reordered] {
        assert_eq!(book.current_at(Qingmo), Some(Cargo));
        assert_eq!(book.current_at(Chixia), None);
        assert_eq!(
            chapter
                .into_iter()
                .find(|q| book.stage(*q, 50) == Stage::Deliver),
            Some(Letter)
        );
        assert_eq!(book.stage(Cargo, 50), Stage::Active(2));
        book.validate().unwrap();
        book = serde_json::from_slice(&serde_json::to_vec(&book).unwrap()).unwrap();
    }
    book.cycle_at(Chixia);
    assert_eq!(book.current_at(Chixia), Some(Letter));
    assert_eq!(book.current_at(Qingmo), Some(Cargo));
}

#[test]
fn no_foreign_selections_or_unowned_clues() {
    for bad in [
        r#"{"selections":{"Chixia":"Cargo"}}"#,
        r#"{"inspected":{"Letter":1}}"#,
        r#"{"active":{"Wolves":1},"inspected":{"Wolves":1}}"#,
    ] {
        let q: Quests = serde_json::from_str(bad).unwrap();
        assert!(q.validate().is_err(), "{bad}");
    }
}
