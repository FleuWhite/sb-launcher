use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct BuiltinServer {
    pub number: u16,
    pub name: &'static str,
    pub host: &'static str,
    pub port: u16,
}

pub const BUILTIN_SERVERS: &[BuiltinServer] = &[
    BuiltinServer {
        number: 1,
        name: "Phoenix",
        host: "phoenix.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 2,
        name: "Tucson",
        host: "tucson.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 3,
        name: "Scottdale",
        host: "scottdale.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 4,
        name: "Chandler",
        host: "chandler.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 5,
        name: "Brainburg",
        host: "brainburg.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 6,
        name: "Saint-Rose",
        host: "saintrose.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 7,
        name: "Mesa",
        host: "mesa.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 8,
        name: "Red-Rock",
        host: "redrock.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 9,
        name: "Yuma",
        host: "yuma.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 10,
        name: "Surprise",
        host: "surprise.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 11,
        name: "Prescott",
        host: "prescott.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 12,
        name: "Glendale",
        host: "glendale.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 13,
        name: "Kingman",
        host: "kingman.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 14,
        name: "Winslow",
        host: "winslow.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 15,
        name: "Payson",
        host: "payson.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 16,
        name: "Gilbert",
        host: "gilbert.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 17,
        name: "Show Low",
        host: "showlow.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 18,
        name: "Casa-Grande",
        host: "casagrande.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 19,
        name: "Page",
        host: "page.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 20,
        name: "Sun-City",
        host: "suncity.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 21,
        name: "Queen-Creek",
        host: "queencreek.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 22,
        name: "Sedona",
        host: "sedona.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 23,
        name: "Holiday",
        host: "holiday.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 24,
        name: "Wednesday",
        host: "wednesday.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 25,
        name: "Yava",
        host: "yava.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 26,
        name: "Faraway",
        host: "faraway.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 27,
        name: "Bumble Bee",
        host: "bumblebee.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 28,
        name: "Christmas",
        host: "christmas.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 29,
        name: "Mirage",
        host: "mirage.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 30,
        name: "Love",
        host: "love.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 31,
        name: "Drake",
        host: "drake.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 32,
        name: "Space",
        host: "space.arizona-rp.com",
        port: 7777,
    },
    BuiltinServer {
        number: 33,
        name: "Home",
        host: "home.arizona-rp.com",
        port: 7777,
    },
];

pub fn find_by_number(number: u16) -> Option<&'static BuiltinServer> {
    BUILTIN_SERVERS.iter().find(|s| s.number == number)
}

pub fn find_by_host(host: &str) -> Option<&'static BuiltinServer> {
    let normalized = host.trim().to_ascii_lowercase();
    BUILTIN_SERVERS
        .iter()
        .find(|s| s.host.eq_ignore_ascii_case(&normalized))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_servers_by_number_and_host() {
        let space = find_by_number(32).expect("Space must exist");
        assert_eq!(space.name, "Space");
        assert_eq!(space.host, "space.arizona-rp.com");
        assert_eq!(space.port, 7777);

        let matched = find_by_host("SPACE.ARIZONA-RP.COM").expect("case-insensitive host match");
        assert_eq!(matched.number, 32);

        let casa = find_by_host("casagrande.arizona-rp.com").expect("Casa-Grande host match");
        assert_eq!(casa.number, 18);
    }
}
