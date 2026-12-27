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
        selected: 0,
        class_index: 0,
        delete_confirm: false,
        notice: String::new(),
    }
}

fn visible_controls(p: &Panel) -> Vec<Control> {
    use Control::*;
    let all = [
        Hint,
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
                Step::Account | Step::Password | Step::Repeat | Step::Confirm(..)
            ),
            Secondary => !matches!(p.step, Step::Waiting | Step::Connected),
            Hint => !p.line(c).is_empty(),
            Notice => !p.notice_line().0.is_empty(),
            Offline | Launcher => false,
        })
        .collect()
}

fn overlaps(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    let (ax, ay, aw, ah) = a;
    let (bx, by, bw, bh) = b;
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

#[test]
fn account_and_takeover_controls_have_expected_rows_and_zero_overlaps() {
    let mut p = panel();
    p.notice = "测试提示".into();
    let cases: &[(bool, Step, &[u8])] = &[
        (false, Step::Account, &[0, 1]),
        (true, Step::Account, &[0, 1, 2]),
        (true, Step::Repeat, &[0, 1, 2]),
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
fn register_fields_render_labels_and_badges() {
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
}

#[test]
fn roster_reads_occupation_school_and_status_and_excludes_taken_names() {
    let mut p = panel();
    p.roles =
        vec![json!({"slot": 1, "name": "沈听澜", "level": 34, "school":"Archer", "hosted":true})];
    assert_eq!(p.card(1).description(), "弓手    Lv.34    托管中");
    assert!(matches!(p.card(2), Card::Empty));
    p.step = Step::Create(2);
    p.name = "青墨".into();
    p.preedit = "jianke".into();
    p.role_click(crate::login::Control::Secondary, 0);
    assert!(p.preedit.is_empty());
    assert_ne!(p.name, "沈听澜");
    assert!(game_core::validate_name(&p.name).is_ok());
}
