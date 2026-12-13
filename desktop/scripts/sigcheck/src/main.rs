// 用 updater 插件同款的 minisign-verify 验签，供 verify-live-update.sh 调用。
// 参数：<文件> <.sig> <公钥(base64)> [更多候选公钥...]；任一候选验过即算通过。
use base64::Engine;
use minisign_verify::{PublicKey, Signature};

fn unbox(value: &str) -> String {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(value.trim())
        .expect("不是合法的 base64");
    // 清单里的 signature 和 tauri.conf.json 里的 pubkey，都是 base64 包起来的 minisign 文本
    String::from_utf8(bytes).expect("base64 解开之后不是 minisign 文本")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        eprintln!("用法：sigcheck <文件> <.sig> <公钥(base64)> [更多候选公钥...]");
        std::process::exit(2);
    }
    let data = std::fs::read(&args[1]).unwrap_or_else(|e| panic!("读不了 {}: {e}", args[1]));
    let raw =
        std::fs::read_to_string(&args[2]).unwrap_or_else(|e| panic!("读不了 {}: {e}", args[2]));
    // 清单里的 signature 是 base64 包起来的 minisign 文本；也接受未经包装的 .sig 原文
    let sig_text = if raw.trim_start().starts_with("untrusted comment") {
        raw
    } else {
        unbox(&raw)
    };
    let sig = Signature::decode(&sig_text).expect("signature decode");
    println!("sig trusted_comment={:?}", sig.trusted_comment());
    let mut valid = false;
    for (i, pub_b64) in args[3..].iter().enumerate() {
        let pk = PublicKey::decode(&unbox(pub_b64)).expect("public key decode");
        match pk.verify(&data, &sig, true) {
            Ok(()) => {
                println!("candidate_{}: VALID", i + 1);
                valid = true;
            }
            Err(e) => println!("candidate_{}: INVALID ({e})", i + 1),
        }
    }
    if !valid {
        std::process::exit(1);
    }
}
