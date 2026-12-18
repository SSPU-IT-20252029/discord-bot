/// Modal pro zadání ověřovacího kódu
#[derive(Debug, poise::Modal)]
#[name = "Zadej ověřovací kód"]
pub struct VerifyCodeModal {
    #[name = "6-místný kód"]
    #[placeholder = "123456"]
    #[min_length = 6]
    #[max_length = 6]
    pub code: String,
}
