//! UIKit archive checks using small, self-contained Interface Builder documents.
use super::*;

#[test]
fn paragraph_metrics_survive_in_the_attributed_run() {
    for tag in ["label", "textView"] {
        let body = format!(
            r#"<{tag} id="caption" usesAttributedText="YES">
            <attributedString key="attributedText"><fragment content="Hello"><attributes>
                <paragraphStyle key="NSParagraphStyle" lineSpacing="2.5" minimumLineHeight="12"
                    maximumLineHeight="24" lineHeightMultiple="1.25" tighteningFactorForTruncation="0.0"/>
            </attributes></fragment></attributedString>
        </{tag}>"#
        );
        let objects = xib_objects(&body, "App").unwrap();
        let view = class(
            &objects,
            if tag == "label" {
                "UILabel"
            } else {
                "UITextView"
            },
        );
        let text = &objects[reference(view, "UIAttributedText")];
        let attrs = dictionary(&objects, reference(text, "NSAttributes"));
        let paragraph = &objects[attrs["NSParagraphStyle"]];
        for (key, expected) in [
            ("NSLineSpacing", 2.5),
            ("NSMinLineHeight", 12.0),
            ("NSMaxLineHeight", 24.0),
            ("NSLineHeightMultiple", 1.25),
        ] {
            assert_eq!(value(paragraph, key), &Read::Double(expected));
        }
    }
}

#[test]
fn unsupported_paragraph_metrics_are_reported() {
    for (key, input) in [
        ("tighteningFactorForTruncation", "0.25"),
        ("lineSpacing", "-1"),
        ("minimumLineHeight", "NaN"),
        ("maximumLineHeight", "inf"),
        ("lineHeightMultiple", "many"),
    ] {
        let body = format!(
            r#"<textView id="note"><attributedString key="attributedText">
            <fragment content="Note"><attributes>
                <paragraphStyle key="NSParagraphStyle" {key}="{input}"/>
            </attributes></fragment>
        </attributedString></textView>"#
        );
        assert!(xib_objects(&body, "App").unwrap_err().contains(key));
    }
}

#[test]
fn system_catalog_text_color_is_not_a_named_asset() {
    let body = r#"<textView id="summary" text="Summary">
        <color key="textColor" colorSpace="catalog" catalog="System" name="textColor"/>
    </textView>"#;
    let objects = xib_objects(body, "App").unwrap();
    let view = class(&objects, "UITextView");
    let text = &objects[reference(view, "UIAttributedText")];
    let attrs = dictionary(&objects, reference(text, "NSAttributes"));
    let color = &objects[attrs["NSColor"]];
    assert_eq!(attrs["NSColor"], reference(view, "UITextColor"));
    for key in ["UIRed", "UIGreen", "UIBlue"] {
        assert_eq!(value(color, key), &Read::Float(0.0));
    }
    assert_eq!(value(color, "UIAlpha"), &Read::Float(1.0));
    assert!(xib_objects(&body.replace("System", "Custom"), "App").is_err());
}

#[test]
fn device_rgb_only_accepts_black_and_white_with_valid_alpha() {
    let body = r#"<view id="swatch"><color key="backgroundColor" colorSpace="deviceRGB"
        red="0" green="0" blue="0" alpha="0.5"/></view>"#;
    for (xml, expected) in [
        (body.to_string(), 0.0),
        (body.replace("=\"0\"", "=\"1\""), 1.0),
    ] {
        let objects = xib_objects(&xml, "App").unwrap();
        let color = &objects[reference(class(&objects, "UIView"), "UIBackgroundColor")];
        for key in ["UIRed", "UIGreen", "UIBlue"] {
            assert_eq!(value(color, key), &Read::Float(expected));
        }
        assert_eq!(value(color, "UIAlpha"), &Read::Float(0.5));
    }
    for invalid in [
        body.replace("red=\"0\"", "red=\"1\""),
        body.replace("0.5", "1.5"),
    ] {
        assert!(
            xib_objects(&invalid, "App")
                .unwrap_err()
                .contains("deviceRGB")
        );
    }
}

#[test]
fn runtime_attributes_target_the_constraint_in_the_view() {
    let objects = xib_objects(
        r#"<view id="box"><constraints>
        <constraint id="width" firstAttribute="width" constant="48">
            <userDefinedRuntimeAttributes>
                <userDefinedRuntimeAttribute type="boolean" keyPath="exampleFlag" value="YES"/>
            </userDefinedRuntimeAttributes>
        </constraint>
    </constraints></view>"#,
        "App",
    )
    .unwrap();
    let constraints = &objects[reference(class(&objects, "UIView"), "UIViewAutolayoutConstraints")];
    let pairs = &objects[reference(&objects[0], "UINibKeyValuePairsKey")];
    let pair = &objects[reference(pairs, nib::ELEMENT)];
    assert_eq!(
        reference(pair, "UIObject"),
        reference(constraints, nib::ELEMENT)
    );
    assert_eq!(
        string(&objects[reference(pair, "UIKeyPath")]),
        "exampleFlag"
    );
    assert_eq!(
        value(&objects[reference(pair, "UIValue")], "NS.intval"),
        &Read::Int(1)
    );
}

#[test]
fn table_prototypes_install_their_own_traits_and_accessibility() {
    let objects = xib_objects(
        r#"<tableView id="list" separatorStyle="none" delaysContentTouches="NO"
        contentViewInsetsToSafeArea="NO" layoutMarginsFollowReadableWidth="YES">
        <prototypes><tableViewCell id="row" reuseIdentifier="Row">
            <tableViewCellContentView key="contentView" id="content"/>
            <accessibility key="accessibilityConfiguration" identifier="row"/>
            <variation key="widthClass=compact" hidden="YES"/>
        </tableViewCell></prototypes>
    </tableView>"#,
        "App",
    )
    .unwrap();
    let table = class(&objects, "UITableView");
    assert_eq!(value(table, "UISeparatorStyleIOS9AndLater"), &Read::Int(0));
    assert_eq!(value(table, "UIDelaysContentTouches"), &Read::Bool(false));
    assert_eq!(
        value(table, "UIInsetsContentViewsToSafeArea"),
        &Read::Bool(false)
    );
    assert_eq!(
        value(table, "UIViewLayoutMarginsFollowReadableWidth"),
        &Read::Bool(true)
    );
    let data = &objects[reference(class(&objects, "UINib"), "archiveData")];
    let Read::Data(bytes) = value(data, "NS.bytes") else {
        panic!("missing prototype data")
    };
    let cell = read::parse(bytes);
    let configs = &cell[reference(&cell[0], "UINibAccessibilityConfigurationsKey")];
    let config = &cell[reference(configs, nib::ELEMENT)];
    assert_eq!(
        string(&cell[reference(config, "UIAccessibilityIdentifier")]),
        "row"
    );
    let lists = &cell[reference(&cell[0], "UINibTraitStorageListsKey")];
    let list = &cell[reference(lists, nib::ELEMENT)];
    assert_eq!(
        reference(list, "UITopLevelObject"),
        reference(config, "UIAccessibileObject")
    );
}

#[test]
fn slider_and_progress_track_colors_reach_the_controls() {
    let objects = xib_objects(
        r#"<slider id="level">
        <color key="minimumTrackTintColor" colorSpace="sRGB" red="1"/>
        <color key="maximumTrackTintColor" colorSpace="sRGB" blue="1"/>
    </slider><progressView id="progress">
        <color key="progressTintColor" colorSpace="sRGB" red="1"/>
        <color key="trackTintColor" colorSpace="sRGB" blue="1"/>
    </progressView>"#,
        "App",
    )
    .unwrap();
    for (control, red, blue) in [
        ("UISlider", "UIMinimumTintColor", "UIMaximumTintColor"),
        (
            "UIProgressView",
            "UIProgressProgressTintColor",
            "UIProgressTrackTintColor",
        ),
    ] {
        let view = class(&objects, control);
        assert_eq!(
            value(&objects[reference(view, red)], "UIRed"),
            &Read::Float(1.0)
        );
        assert_eq!(
            value(&objects[reference(view, blue)], "UIBlue"),
            &Read::Float(1.0)
        );
    }
}

#[test]
fn controller_bars_and_extended_edges_are_archived_together() {
    let xml = r#"<document type="com.apple.InterfaceBuilder3.CocoaTouch.Storyboard.XIB" initialViewController="nav">
        <scenes><scene><objects><navigationController id="nav" hidesBottomBarWhenPushed="YES">
            <extendedEdge key="edgesForExtendedLayout" top="YES" left="NO" bottom="YES"/>
            <navigationBar key="navigationBar" id="bar"/>
            <toolbar key="toolbar" id="tools"/>
        </navigationController></objects></scene></scenes>
    </document>"#;
    let document = sweetpad_lib::xcscheme::parse(xml).unwrap();
    let output = storyboard::compile(&document, &Options::default()).unwrap();
    let objects = read::parse(&output.nibs[0].1);
    let nav = class(&objects, "UIClassSwapper");
    assert_eq!(value(nav, "UIKeyEdgesForExtendedLayout"), &Read::Int(5));
    assert_eq!(value(nav, "UIHidesBottomBarWhenPushed"), &Read::Bool(true));
    assert_eq!(
        objects[reference(nav, "UINavigationBar")].class,
        "UINavigationBar"
    );
    let toolbar = &objects[reference(nav, "UIToolbar")];
    assert_eq!(toolbar.class, "UIToolbar");
    assert_eq!(value(toolbar, "UIAutoresizingMask"), &Read::Int(10));
}
