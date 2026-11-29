#![allow(dead_code)]

use iocraft::{element, AnyElement, Component, Element, Percent, Props};

#[derive(Default)]
struct MyComponent;

#[derive(Default, Props)]
struct MyComponentProps {
    foo: String,
    percent: Percent,
    children: Vec<Element<'static, MyComponent>>,
}

impl Component for MyComponent {
    type Props<'a> = MyComponentProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

struct MyContainer;

#[derive(Default, Props)]
struct MyContainerProps {
    children: Vec<AnyElement<'static>>,
}

impl Component for MyContainer {
    type Props<'a> = MyContainerProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

struct MyGenericComponent<T: Sync + 'static> {
    _marker: std::marker::PhantomData<&'static T>,
}

#[derive(Default, Props)]
struct MyGenericComponentProps<T: Send + Sync> {
    items: Vec<T>,
}

impl<T: Send + Sync + 'static> Component for MyGenericComponent<T> {
    type Props<'a> = MyGenericComponentProps<T>;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self {
            _marker: std::marker::PhantomData,
        }
    }
}

#[derive(Debug, PartialEq)]
struct RequiredValue(u32);

#[derive(Props)]
struct RequiredComponentProps {
    optional: String,
    #[iocraft(required)]
    required: RequiredValue,
    #[iocraft(required)]
    second: RequiredValue,
}

struct RequiredComponent;

impl Component for RequiredComponent {
    type Props<'a> = RequiredComponentProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

#[derive(Props)]
struct ManualDefaultComponentProps {
    name: String,
    width: u32,
}

impl Default for ManualDefaultComponentProps {
    fn default() -> Self {
        Self {
            name: "world".into(),
            width: 30,
        }
    }
}

struct ManualDefaultComponent;

impl Component for ManualDefaultComponent {
    type Props<'a> = ManualDefaultComponentProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

#[derive(Default, Props)]
struct DropComponentProps {
    name: String,
}

impl Drop for DropComponentProps {
    fn drop(&mut self) {}
}

struct DropComponent;

impl Component for DropComponent {
    type Props<'a> = DropComponentProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

#[test]
fn minimal() {
    let _: Element<MyComponent> = element!(MyComponent);
}

#[test]
fn fully_qualified_type() {
    pub mod foo {
        pub mod bar {
            pub type MyComponent = crate::MyComponent;
        }
    }
    let _: Element<MyComponent> = element!(foo::bar::MyComponent);
    let _: Element<::iocraft::components::View> = element!(::iocraft::components::View);
}

#[test]
fn props() {
    let e = element! {
        MyComponent(foo: "bar")
    };
    assert_eq!(e.props.foo, "bar");
}

#[test]
fn required_prop() {
    let e = element! {
        RequiredComponent(required: RequiredValue(42), second: RequiredValue(7))
    };
    assert_eq!(e.props.optional, "");
    assert_eq!(e.props.required, RequiredValue(42));
    assert_eq!(e.props.second, RequiredValue(7));
}

#[test]
fn manual_default_props() {
    let e = element!(ManualDefaultComponent);
    assert_eq!(e.props.name, "world");
    assert_eq!(e.props.width, 30);

    let e = element!(ManualDefaultComponent(width: 10u32));
    assert_eq!(e.props.name, "world");
    assert_eq!(e.props.width, 10);
}

#[test]
fn children() {
    let e = element! {
        MyComponent {
            MyComponent(foo: "bar")
        }
    };
    assert_eq!(e.props.children.len(), 1);
    assert_eq!(e.props.children[0].props.foo, "bar");
}

#[test]
fn any_children() {
    let e = element! {
        MyContainer {
            MyContainer
            MyComponent(foo: "bar")
        }
    };
    assert_eq!(e.props.children.len(), 2);
}

#[test]
fn code_interpolation_none() {
    let e = element! {
        MyContainer {
            MyContainer
            #(None::<AnyElement<'static>>)
        }
    };
    assert_eq!(e.props.children.len(), 1);
}

#[test]
fn code_interpolation_any() {
    let e = element! {
        MyContainer {
            MyContainer
            #(element!(MyContainer).into_any())
        }
    };
    assert_eq!(e.props.children.len(), 2);
}

#[test]
fn code_interpolation_single_child() {
    let e = element! {
        MyContainer {
            MyContainer
            #(element!(MyComponent))
        }
    };
    assert_eq!(e.props.children.len(), 2);
}

#[test]
fn percent() {
    let e = element! {
        MyContainer {
            MyComponent(percent: 50pct)
            MyComponent(percent: 50.0pct)
        }
    };
    assert_eq!(e.props.children.len(), 2);
}

#[test]
fn comment() {
    let e = element! {
        MyContainer {
            // This is a comment!
            MyContainer
        }
    };
    assert_eq!(e.props.children.len(), 1);
}

#[test]
fn key() {
    let e = element! {
        MyContainer(key: "foo") {
            MyContainer
        }
    };
    assert_eq!(e.props.children.len(), 1);
}

#[test]
fn generics() {
    let e = element! {
        MyGenericComponent<i32>(items: vec![0])
    };
    assert_eq!(vec![0], e.props.items);
}

#[test]
fn deterministic_keys() {
    // Verify that element keys are deterministic across invocations.
    // This is important for reproducible builds: the element! macro must
    // produce the same output on every compilation.
    fn make_elements() -> (Element<'static, MyComponent>, Element<'static, MyComponent>) {
        let a = element!(MyComponent);
        let b = element!(MyComponent);
        (a, b)
    }
    let (a1, b1) = make_elements();
    let (a2, b2) = make_elements();
    assert_eq!(a1.key, a2.key, "same call site should produce the same key");
    assert_eq!(b1.key, b2.key, "same call site should produce the same key");
    assert_ne!(
        a1.key, b1.key,
        "different call sites should produce different keys"
    );
}

#[test]
fn drop_props() {
    let e = element!(DropComponent(name: "foo"));
    assert_eq!(e.props.name, "foo");
}

#[derive(Debug, Default, PartialEq)]
struct FromF64(f64);

impl From<f64> for FromF64 {
    fn from(value: f64) -> Self {
        Self(value)
    }
}

#[derive(Props)]
struct FloatComponentProps {
    a: f32,
    b: Option<f32>,
    c: f64,
    d: FromF64,
    r#type: f32,
    #[iocraft(required)]
    required: f32,
}

struct FloatComponent;

impl Component for FloatComponent {
    type Props<'a> = FloatComponentProps;

    fn new(_props: &Self::Props<'_>) -> Self {
        Self
    }
}

#[test]
#[deny(warnings)]
fn float_literals() {
    let e = element! {
        FloatComponent(a: 1.5, b: -2.5, c: 3.5, d: 4.5, r#type: -5.5, required: 6.5)
    };
    assert_eq!(e.props.a, 1.5);
    assert_eq!(e.props.b, Some(-2.5));
    assert_eq!(e.props.c, 3.5);
    assert_eq!(e.props.d, FromF64(4.5));
    assert_eq!(e.props.r#type, -5.5);
    assert_eq!(e.props.required, 6.5);
}
