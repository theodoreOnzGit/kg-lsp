use crate::model::Pack;

pub fn parse_pack_toml(input: &str) -> Result<Pack, toml::de::Error> {
    toml::from_str(input)
}
