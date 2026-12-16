use indexmap::IndexMap;

pub(crate) fn encode<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("lists and maps of strings and numbers always encode")
}

pub(crate) fn decode_strings(text: &str) -> serde_json::Result<Vec<String>> {
    serde_json::from_str(text)
}

pub(crate) fn decode_longs(text: &str) -> serde_json::Result<Vec<i64>> {
    serde_json::from_str(text)
}

pub(crate) fn decode_amounts_by_member_id(text: &str) -> serde_json::Result<IndexMap<String, i64>> {
    serde_json::from_str(text)
}
