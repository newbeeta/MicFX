use serde_json::{json, Value as V};
pub fn num(v: &V) -> f32 {
    v.as_f64().unwrap_or_default() as f32
}
pub fn st(v: &V) -> &str {
    v.as_str().unwrap_or("")
}
pub fn ix(v: &V) -> usize {
    v.as_u64().unwrap_or_default() as usize
}
pub fn list(v: &V) -> &[V] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn data() -> V {
    serde_json::from_str(include_str!("../assets/native.json")).unwrap()
}
pub fn patch(d: &V, f: &V, bypass: [bool; 6]) -> V {
    let mut a = json!({});
    for (t, g) in list(&d["groups"]).iter().enumerate() {
        if bypass[t] {
            continue;
        }
        for slot in list(g) {
            let s = ix(&slot["slot"]).to_string();
            if f["on"][&s] != true {
                continue;
            }
            let id = ix(&f["types"][&s]);
            let p = &f["params"][id];
            if id == 3 {
                a["lowBand"] = f["lowBand"].clone();
                a["highBand"] = f["highBand"].clone()
            }
            let mut v = p.clone();
            let add = match id {
                19 => vec![0, 0],
                23 => vec![0],
                26 => vec![14],
                29 => vec![ix(&f["voice"])],
                _ => vec![],
            };
            for n in add {
                if let Some(x) = v.as_array_mut() {
                    x.push(json!(n))
                }
            }
            a[st(&d["keys"][id])] = match id {
                20 => json!([40, p[0], p[1], 100. - num(&p[2]), p[3], 0, 1]),
                21 => json!([p[0], p[1], 20, 45, p[3], p[2], 2]),
                22 => json!([p[0], p[1], p[2], 60, p[3], 0, 3]),
                24 => json!([p[0], p[0], p[1], 0, p[2], 1]),
                25 => json!([p[0], p[0], p[1], p[2], p[3], 2]),
                27 => json!([0.75, num(&p[0]) * 2., 0, p[3], p[1], p[2], 1]),
                _ => v,
            };
        }
    }
    let eq = ix(&f["eq"]);
    let mut bands = json!([]);
    if !bypass[0] {
        bands = if eq == 2 {
            f["bands"][2].clone()
        } else {
            V::Array(
                list(&d["freq"][eq])
                    .iter()
                    .enumerate()
                    .map(|(i, h)| json!([h, f["bands"][eq][i], if eq == 0 { 2.1 } else { 4.3 }]))
                    .collect(),
            )
        }
    }
    json!({"active":a,"bands":bands,"filters":if eq==2{f["filters"].clone()}else{json!([])},"wet":f["wet"],"b":f["b"]})
}
pub fn resolve<'a>(device: &'a V, id: &'a V) -> &'a str {
    if st(id).is_empty() {
        st(&device["def"])
    } else if list(&device["list"]).iter().any(|r| r[0] == *id) {
        st(id)
    } else {
        ""
    }
}
pub fn route<'a>(dev: &'a V, key: &str) -> &'a str {
    if matches!(key, "vb" | "micfx") {
        if list(&dev["input"][key]).len() == 1 && list(&dev["output"][key]).len() == 1 {
            return st(&dev["output"][key][0][0]);
        }
    } else if let Some(row) = list(&dev["output"]["virtual"]).iter().find(|x| x[0] == key) {
        return st(&row[0]);
    }
    ""
}
#[test]
fn parity() {
    let d = data();
    let expected: V = serde_json::from_str(include_str!("../qa/native-presets.json")).unwrap();
    for (i, f) in list(&d["presets"]).iter().enumerate() {
        let p = patch(&d, f, [false; 6]);
        let orig: crate::dsp::Patch = serde_json::from_value(expected[i].clone()).unwrap();
        let got: crate::dsp::Patch = serde_json::from_value(p.clone()).unwrap();
        assert_eq!(orig.active, got.active);
        assert_eq!(orig.bands, got.bands);
        assert_eq!(orig.filters, got.filters);
        assert_eq!(orig.b, got.b);
        assert_eq!(orig.wet, got.wet);
        let _: crate::dsp::Patch = serde_json::from_value(p).unwrap();
        let p = patch(&d, f, [true; 6]);
        assert_eq!(p["bands"], json!([]));
        assert_eq!(p["active"], json!({}));
    }
}
pub fn valid(d: &V, f: &V) -> bool {
    if !f["eq"].is_u64()
        || ix(&f["eq"]) > 2
        || !f["on"].is_object()
        || list(&f["lowBand"]).len() != list(&d["schema"][3]["params"]).len()
        || list(&f["highBand"]).len() != list(&d["schema"][3]["params"]).len()
        || list(&f["b"]).len() != 6
        || list(&f["bands"][0]).len() != 15
        || list(&f["bands"][1]).len() != 31
        || !(1..=16).contains(&list(&f["bands"][2]).len())
        || list(&f["filters"]).len() != list(&f["bands"][2]).len()
        || !list(&f["bands"][2]).iter().all(|b| {
            list(b).len() == 3 && num(&b[0]) >= 20. && num(&b[0]) <= 20000. && num(&b[2]) >= 0.1
        })
    {
        return false;
    }
    for g in list(&d["groups"]).iter().flat_map(list) {
        let s = ix(&g["slot"]).to_string();
        if !list(&g["items"])
            .iter()
            .any(|item| item["id"] == f["types"][&s])
        {
            return false;
        }
    }
    list(&d["schema"])
        .iter()
        .enumerate()
        .all(|(i, p)| list(&f["params"][i]).len() == list(&p["params"]).len())
        && serde_json::from_value::<crate::dsp::Patch>(patch(d, f, [false; 6])).is_ok()
}
