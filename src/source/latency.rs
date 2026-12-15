//! round trip time to the internet through a network: the time a TCP connection takes to open
//! to a public DNS server. an app cannot send a real ping, which needs privileges

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

/// Google public DNS, which also answers on TCP
const TARGET_V4: IpAddr = IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8));
const TARGET_V6: IpAddr = IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888));
const PORT: u16 = 53;
const TIMEOUT: Duration = Duration::from_secs(2);
/// a measure is used again for this long, seconds
const AGE: f64 = 30.0;

fn target(local: IpAddr) -> SocketAddr {
    SocketAddr::new(if local.is_ipv4() { TARGET_V4 } else { TARGET_V6 }, PORT)
}

/// whether what goes to the internet leaves with this address of the phone.
/// connecting a UDP socket sends nothing: it only makes the system choose the route
fn routed(local: IpAddr) -> bool {
    let any: IpAddr = if local.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let used = UdpSocket::bind((any, 0)).and_then(|socket| {
        socket.connect(target(local))?;
        socket.local_addr()
    });
    used.map_or(false, |used| used.ip() == local)
}

/// milliseconds to reach the internet from this address of the phone. nothing when the internet
/// is reached through another network, infinite when it is through this one and nothing answers
pub fn measure(local: IpAddr) -> Option<f64> {
    if !routed(local) {
        return None;
    }
    let started = Instant::now();
    match TcpStream::connect_timeout(&target(local), TIMEOUT) {
        Ok(_) => {}
        // a refusal came back from the server as well
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {}
        Err(_) => return Some(f64::INFINITY),
    }
    Some(started.elapsed().as_secs_f64() * 1000.0)
}

/// the latency of one network, measured again when the last measure is old
#[derive(Default)]
pub struct Latency {
    /// when, for which address, and what was found
    last: Option<(f64, String, Option<f64>)>,
}

impl Latency {
    pub fn get(&mut self, address: Option<&str>, time: f64) -> Option<f64> {
        self.get_with(address, time, measure)
    }

    fn get_with(&mut self, address: Option<&str>, time: f64, measure: impl Fn(IpAddr) -> Option<f64>) -> Option<f64> {
        let address = address?;
        if let Some((when, of, found)) = &self.last {
            if of == address && (time - when).abs() < AGE {
                return *found;
            }
        }
        let found = address.parse().ok().and_then(measure);
        self.last = Some((time, address.to_owned(), found));
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_measure_is_kept_for_a_while() {
        let count = Cell::new(0.0);
        let measure = |_: IpAddr| {
            count.set(count.get() + 1.0);
            Some(count.get())
        };
        let mut latency = Latency::default();
        assert_eq!(latency.get_with(Some("10.0.0.1"), 0.0, measure), Some(1.0));
        assert_eq!(latency.get_with(Some("10.0.0.1"), 20.0, measure), Some(1.0));
        assert_eq!(latency.get_with(Some("10.0.0.1"), 31.0, measure), Some(2.0));
        // another address is another route
        assert_eq!(latency.get_with(Some("10.0.0.2"), 32.0, measure), Some(3.0));
        assert_eq!(latency.get_with(Some("fe80::1"), 33.0, measure), Some(4.0));
    }

    #[test]
    fn without_an_address_nothing_is_measured() {
        let mut latency = Latency::default();
        let never = |_: IpAddr| -> Option<f64> { panic!("measured") };
        assert_eq!(latency.get_with(None, 0.0, never), None);
        assert_eq!(latency.get_with(Some("not an address"), 0.0, never), None);
    }

    #[test]
    fn an_address_the_phone_does_not_have_is_not_the_route() {
        // (a documentation address)
        assert!(!routed("192.0.2.77".parse().unwrap()));
    }
}
