use super::*;
use serde_json::json;

fn panel() -> Panel {
    let (tx, _rx) = std::sync::mpsc::channel();
    let (_etx, erx) = std::sync::mpsc::channel();
    Panel {
        tx,
        inbox: std::sync::Mutex::new(erx),
        register: false,
        repeat: String::new(),
        step: Step::Account,
        user: String::new(),
        password: String::new(),
        name: String::new(),
        preedit: String::new(),
        roles: vec![],
        class_index: 0,
        notice: String::new(),
    }
}

fn visible_controls(p: &Panel) -> Vec<Control> {
    use Control::*;
    let all = [
        Hint,
        Random,
        Row(0),
        Row(1),
        Row(2),
        Row(3),
        Row(4),
        Row(5),
        Notice,
        Primary,
        Secondary,
    ];
    all.into_iter()
        .filter(|&c| match c {
            Row(i) => p.row_visible(i),
            Primary => matches!(
                p.step,
                Step::Account | Step::Password | Step::Repeat | Step::Create(_) | Step::Confirm(..)
            ),
            Secondary => !matches!(p.step, Step::Waiting | Step::Connected),
            Random => matches!(p.step, Step::Create(_)),
            Hint => !p.line(c).is_empty(),
            Notice => !p.notice_line().0.is_empty(),
            Offline => false,
        })
        .collect()
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

#[test]
fn every_lobby_mode_has_only_expected_rows_and_zero_overlaps() {
    let mut p = panel();
    p.notice = "测试提示".into();
    p.roles = vec![
        json!({"slot": 1, "id": "1", "name": "青墨", "level": 10, "school": "Swordsman"}),
        json!({"slot": 4, "id": "2", "name": "晚照", "level": 20, "school": "Swordsman", "online": true}),
    ];
    let cases: &[(bool, Step, &[u8])] = &[
        (false, Step::Account, &[0, 1]),
        (true, Step::Account, &[0, 1, 2]),
        (true, Step::Repeat, &[0, 1, 2]),
        (false, Step::Pick, &[0, 1, 2, 3, 4, 5]),
        (false, Step::Create(2), &[0, 1, 2]),
        (false, Step::Confirm("1".into(), 1), &[]),
        (false, Step::Waiting, &[]),
    ];
    for (register, step, expected_rows) in cases {
        p.register = *register;
        p.step = step.clone();
        let actual_rows: Vec<u8> = (0..6).filter(|&i| p.row_visible(i)).collect();
        assert_eq!(
            actual_rows, *expected_rows,
            "register={register} step={step:?}"
        );
        let visible = visible_controls(&p);
        for (i, &a) in visible.iter().enumerate() {
            let ra = p.control_rect(a);
            assert!(
                ra.1 + ra.3 <= 586.,
                "control {a:?} overflows panel bottom in register={register} step={step:?}: {ra:?}"
            );
            for &b in &visible[i + 1..] {
                let rb = p.control_rect(b);
                assert!(
                    !overlaps(ra, rb),
                    "controls {a:?} {ra:?} and {b:?} {rb:?} overlap in register={register} step={step:?}"
                );
            }
        }
    }
}

#[test]
fn register_and_create_fields_render_labels_badges_and_preedit() {
    let mut p = panel();
    p.register = true;
    p.step = Step::Account;
    let f0 = p.field_view(0).unwrap();
    let f1 = p.field_view(1).unwrap();
    let f2 = p.field_view(2).unwrap();
    assert_eq!(f0.label, "账　　号");
    assert_eq!(f1.label, "密　　码");
    assert_eq!(f2.label, "确认密码");
    assert!(f0.placeholder && f1.placeholder && f2.placeholder);
    assert!(p.field_view(3).is_none());

    p.user = "yangshifu".into();
    p.password = "short".into();
    p.repeat = "other".into();
    assert_eq!(p.field_view(0).unwrap().badge, "9 / 32");
    assert_eq!(p.field_view(1).unwrap().badge, "5 / 12+");
    assert!(p.field_view(1).unwrap().invalid);
    assert_eq!(p.field_view(2).unwrap().badge, "不一致");
    assert!(p.field_view(2).unwrap().invalid);

    p.password = "123456789012".into();
    p.repeat = "123456789012".into();
    assert_eq!(p.field_view(1).unwrap().badge, "12 位");
    assert!(!p.field_view(1).unwrap().invalid);
    assert_eq!(p.field_view(2).unwrap().badge, "一致");
    assert!(!p.field_view(2).unwrap().invalid);

    p.roles = vec![json!({"slot": 1, "name": "沈听澜"})];
    p.step = Step::Create(2);
    p.name = "青墨".into();
    p.preedit = "jianke".into();
    let name_field = p.field_view(0).unwrap();
    assert_eq!(name_field.label, "名　　号");
    assert_eq!(name_field.value, "青墨");
    assert_eq!(name_field.preedit, "jianke");
    assert!(!name_field.placeholder);
    assert_eq!(name_field.badge, "2 / 8");

    p.click(Control::Random, 0);
    assert!(p.preedit.is_empty());
    assert_ne!(p.name, "沈听澜");
    assert!(game_core::validate_name(&p.name).is_ok());

    p.name = "九八七六五四三二一".into();
    assert_eq!(p.field_view(0).unwrap().badge, "9 / 8");
    assert!(p.field_view(0).unwrap().invalid);
    assert!(p.notice_line().0.contains("最多 8 个字"));
}
