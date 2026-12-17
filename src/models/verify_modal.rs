/// Modal pro zadání e-mailu
#[derive(Debug, poise::Modal)]
#[name = "Ověření e-mailu"]
pub struct VerifyModal {
    #[name = "E-mailová adresa"]
    #[placeholder = "it2531@sspu-opava.cz"]
    #[min_length = 5]
    #[max_length = 100]
    pub email: String,
}
