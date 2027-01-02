//! The names of parts in the language of the user. Inside, a part has its
//! English name: nothing depends on how it is translated.

const LANGUAGES: [&str; 9] = ["pt", "es", "de", "fr", "zh", "ja", "ru", "it", "ko"];

/// English, then in the order of `LANGUAGES`. A longer one stands before
/// one it begins with.
const WORDS: &[(&str, [&str; 9])] = &[
    ("Pipe with socket", ["Tubo com bolsa", "Tubo con copa", "Rohr mit Muffe", "Tube prémanchonné", "承口管", "受口付き管", "Труба с раструбом", "Tubo bicchierato", "소켓 파이프"]),
    ("Pipe", ["Tubo", "Tubo", "Rohr", "Tube", "管", "管", "Труба", "Tubo", "파이프"]),
    ("Elbow", ["Joelho", "Codo", "Bogen", "Coude", "弯头", "エルボ", "Отвод", "Gomito", "엘보"]),
    ("Tee", ["Tê", "Te", "T-Stück", "Té", "三通", "チーズ", "Тройник", "Raccordo a T", "티"]),
    ("Coupling", ["Luva", "Manguito", "Muffe", "Manchon", "接头", "ソケット", "Муфта", "Manicotto", "소켓"]),
    ("Reducing bush", ["Bucha de redução", "Casquillo reductor", "Reduzierhülse", "Réduction simple", "补芯", "ブッシング", "Втулка переходная", "Bussola di riduzione", "부싱"]),
    ("Reducer", ["Redução", "Reducción", "Reduzierstück", "Réduction", "异径管", "レジューサ", "Переход", "Riduzione", "리듀서"]),
    ("Cap", ["Tampão", "Tapón", "Kappe", "Bouchon", "管帽", "キャップ", "Заглушка", "Calotta", "캡"]),
    ("Saddle clamp", ["Colar de tomada", "Collarín de toma", "Anbohrschelle", "Collier de prise en charge", "鞍座", "サドル分水栓", "Седёлка", "Presa a staffa", "새들"]),
    ("Flange adapter", ["Adaptador de flange", "Portabridas con brida", "Bundbuchse mit Flansch", "Collet avec bride", "法兰接头", "フランジアダプタ", "Втулка с фланцем", "Collare con flangia", "플랜지 어댑터"]),
    ("Union ball valve", ["Válvula de esfera com união", "Válvula de bola con unión", "Kugelhahn mit Verschraubung", "Vanne à bille union", "活接球阀", "ユニオンボールバルブ", "Кран шаровой с муфтами", "Valvola a sfera con bocchettoni", "유니온 볼 밸브"]),
    ("Bolt set", ["Jogo de parafusos", "Juego de tornillos", "Schraubensatz", "Jeu de boulons", "螺栓组", "ボルトセット", "Комплект болтов", "Set di bulloni", "볼트 세트"]),
    ("Bolts", ["Parafusos", "Tornillos", "Schrauben", "Boulons", "螺栓", "ボルト", "Болты", "Bulloni", "볼트"]),
    ("Nuts", ["Porcas", "Tuercas", "Muttern", "Écrous", "螺母", "ナット", "Гайки", "Dadi", "너트"]),
    ("Washers", ["Arruelas", "Arandelas", "Scheiben", "Rondelles", "垫圈", "ワッシャー", "Шайбы", "Rondelle", "와셔"]),
    ("Gasket", ["Junta", "Junta", "Dichtung", "Joint", "垫片", "ガスケット", "Прокладка", "Guarnizione", "개스킷"]),
    ("Weld neck flange", ["Flange de pescoço", "Brida de cuello", "Vorschweißflansch", "Bride à collerette", "对焊法兰", "突合せ溶接フランジ", "Фланец воротниковый", "Flangia a collarino", "웰드넥 플랜지"]),
    ("Slip-on flange", ["Flange sobreposto", "Brida deslizante", "Überschiebflansch", "Bride plate à souder", "平焊法兰", "差込み溶接フランジ", "Фланец плоский", "Flangia a sovrapposizione", "슬립온 플랜지"]),
    ("Blind flange", ["Flange cego", "Brida ciega", "Blindflansch", "Bride pleine", "盲法兰", "閉止フランジ", "Фланец глухой", "Flangia cieca", "블라인드 플랜지"]),
    ("Gate valve", ["Válvula de gaveta", "Válvula de compuerta", "Schieber", "Robinet-vanne", "闸阀", "ゲートバルブ", "Задвижка", "Saracinesca", "게이트 밸브"]),
    ("Ball valve", ["Válvula de esfera", "Válvula de bola", "Kugelhahn", "Vanne à bille", "球阀", "ボールバルブ", "Кран шаровой", "Valvola a sfera", "볼 밸브"]),
    ("Check valve", ["Válvula de retenção", "Válvula de retención", "Rückschlagventil", "Clapet anti-retour", "止回阀", "チェックバルブ", "Клапан обратный", "Valvola di ritegno", "체크 밸브"]),
    ("Pump", ["Bomba", "Bomba", "Pumpe", "Pompe", "泵", "ポンプ", "Насос", "Pompa", "펌프"]),
    ("Tank", ["Tanque", "Depósito", "Behälter", "Réservoir", "罐", "タンク", "Бак", "Serbatoio", "탱크"]),
];
const PIECES: [&str; 9] = [" pçs", " pzas", " Stk.", " pcs", "件", "個", " шт.", " pz", "개"];

/// A part's name in a language, as "fr-FR": its first words; sizes stay.
pub fn name(english: &str, language: &str) -> String {
    let Some(k) = LANGUAGES.iter().position(|l| language.split('-').next() == Some(l)) else { return english.into() };
    let Some((all, rest)) = WORDS.iter().find_map(|(e, all)| Some((all, english.strip_prefix(e).filter(|r| r.starts_with(' '))?))) else { return english.into() };
    let rest = rest.strip_suffix(" pcs").map_or(rest.to_string(), |r| format!("{r}{}", PIECES[k]));
    format!("{}{}", all[k], rest.replace(" to ", " x "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_translated_and_sizes_stay() {
        assert_eq!(name("Elbow PVC-U d50 x 3.7 90°", "fr-FR"), "Coude PVC-U d50 x 3.7 90°");
        assert_eq!(name("Reducing bush PVC-U d63 to d50", "pt-BR"), "Bucha de redução PVC-U d63 x d50");
        assert_eq!(name("Union ball valve PVC-U d63", "fr-FR"), "Vanne à bille union PVC-U d63");
        assert_eq!(name("Bolt set M16 x 75, 4 pcs", "de-DE"), "Schraubensatz M16 x 75, 4 Stk.");
        assert_eq!(name("Gasket DN50 PN16, 3 mm", "fr-FR"), "Joint DN50 PN16, 3 mm");
        assert_eq!(name("Bolts M16 x 90, 4 pcs", "de-DE"), "Schrauben M16 x 90, 4 Stk.");
        assert_eq!(name("Pipe with socket PVC-U d110 x 4.2 L6000", "fr-FR"), "Tube prémanchonné PVC-U d110 x 4.2 L6000");
        assert_eq!(name("Pipe PVC-U d63 x 4.7 L332", "en-US"), "Pipe PVC-U d63 x 4.7 L332");
        for n in ["Weld neck flange DN50 PN16", "Slip-on flange DN50 PN16", "Blind flange DN50 PN16", "Gate valve DN50 PN16", "Check valve DN50 PN16", "Cap DN50 60.3 x 3.6"] {
            assert_ne!(name(n, "ja-JP"), n);
        }
    }
}
