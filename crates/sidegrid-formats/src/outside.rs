//! Pictures from the internet: which addresses can be written. The server fetches them, so it has to know the whole address from the file.
use crate::plugin::public_problem;
use url::Url;

/// How an address of a picture begins.
pub const HTTPS: &str = "https://";

/// The address of a picture, or why it is none that is fetched: a public name over https on the usual port, with nothing in it that is
/// only known while it runs.
pub fn picture(address: &str) -> Result<Url, String> {
    if address.contains(['{', '}']) {
        return Err(
            "an address of a picture can't have a value or a setting in it: Sidegrid fetches it, and knows only what is written"
                .into(),
        );
    }
    let url = Url::parse(address).map_err(|_| format!("\"{address}\" is not a web address"))?;
    if url.scheme() != "https" {
        return Err("pictures from outside have to come over https".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the address has a name in front of an @, which hides where it goes".into());
    }
    public_problem(address).map_or(Ok(url), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_public_address_that_is_written_out_is_one() {
        for fine in [
            "https://img.example.com/a.png?size=2#top",
            "https://img.example.com:443/%7Ba%7D.png",
        ] {
            assert!(picture(fine).is_ok(), "{fine}");
        }
        for wrong in [
            "http://img.example.com/a.png",
            "https://img.example.com/{media.title}.png",
            "https://img.example.com:8443/a.png",
            "https://me@img.example.com/a.png",
            "https://me:key@img.example.com/a.png",
            "https://192.168.1.1/a.png",
            "https://0x7f000001/a.png",
            "https://[::1]/a.png",
            "https://localhost/a.png",
            "https://nas.local/a.png",
            "https://nas/a.png",
        ] {
            assert!(picture(wrong).is_err(), "{wrong}");
        }
    }
}
