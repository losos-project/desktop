use crate::{answer::Answer, error::Error, laptop::Laptop};

struct Reply;

impl Reply {
    fn with(body: &str) -> Result<Answer, Error> {
        Answer::from_reply(format!("HTTP/1.0 200 OK\r\nServer: x\r\n\r\n{body}").as_bytes())
    }
}

#[test]
fn only_pictures_named_after_the_laptop_count() {
    let laptop = br#"{"Chassis":"laptop","HardwareVendor":"HUAWEI","HardwareModel":"MACH-WX9"}"#;
    let laptop = Laptop::read(laptop).unwrap().unwrap();
    let answer = Reply::with(
        r#"{"results":[
            {"title":"Huawei MateBook MACH-WX9","url":"https://a.example","thumbnail_src":"https://one"},
            {"title":"MateBook","content":null,"url":"https://a.example/mach_wx9","thumbnail_src":"https://two"},
            {"title":"Huawei WX9","url":"https://a.example","thumbnail_src":"https://three"},
            {"title":"mach wx9 without a small copy","url":"https://a.example"}
        ]}"#,
    );
    assert_eq!(answer.unwrap().of(&laptop), ["https://one", "https://two"]);
}

#[test]
fn an_empty_answer_says_which_engines_refused() {
    let empty = r#"{"results":[],"unresponsive_engines":[["bing images","timeout"]]}"#;
    let error = Reply::with(empty).unwrap_err();
    assert!(
        error.to_string().ends_with("bing images: timeout"),
        "{error}"
    );
}

#[test]
fn a_refusal_is_not_an_answer() {
    let refused = Answer::from_reply(b"HTTP/1.0 403 FORBIDDEN\r\n\r\n{}");
    assert!(matches!(refused, Err(Error::NoAnswer(why)) if why.contains("403")));
}
