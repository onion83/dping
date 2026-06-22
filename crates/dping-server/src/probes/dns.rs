use super::ProbeParams;
use dping::proto::{DnsContent, ProbeContent};
use hickory_resolver::config::{NameServerConfigGroup, ResolverConfig};
use hickory_resolver::name_server::TokioConnectionProvider;
use hickory_resolver::TokioResolver;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let domain = params.domain.as_deref().unwrap_or(&params.host);
    let server_ip = params.dns_server.clone().unwrap_or_default();

    let resolver: TokioResolver = if !server_ip.is_empty() {
        let ip: std::net::IpAddr = server_ip.parse()
            .map_err(|e| anyhow::anyhow!("Invalid DNS server IP '{}': {}", server_ip, e))?;
        let ns_group = NameServerConfigGroup::from_ips_clear(&[ip], 53, true);
        let config = ResolverConfig::from_parts(None, vec![], ns_group);
        TokioResolver::builder_with_config(config, TokioConnectionProvider::default()).build()
    } else {
        TokioResolver::builder_tokio()?.build()
    };

    let qtype = params.qtype.to_uppercase();

    match qtype.as_str() {
        "A" => {
            let lookup = resolver.ipv4_lookup(domain).await?;
            let answer: Vec<String> = lookup.iter().map(|ip| ip.to_string()).collect();
            let ttl = lookup.as_lookup().record_iter().next().map(|r| r.ttl()).unwrap_or(0);
            Ok(ProbeContent::Dns(DnsContent {
                qtype,
                server_ip,
                ttl,
                cname: String::new(),
                answer: answer.join("\n"),
            }))
        }
        "AAAA" => {
            let lookup = resolver.ipv6_lookup(domain).await?;
            let answer: Vec<String> = lookup.iter().map(|ip| ip.to_string()).collect();
            let ttl = lookup.as_lookup().record_iter().next().map(|r| r.ttl()).unwrap_or(0);
            Ok(ProbeContent::Dns(DnsContent {
                qtype,
                server_ip,
                ttl,
                cname: String::new(),
                answer: answer.join("\n"),
            }))
        }
        "MX" => {
            let lookup = resolver.mx_lookup(domain).await?;
            let answer: Vec<String> = lookup
                .iter()
                .map(|mx| format!("{} {}", mx.preference(), mx.exchange()))
                .collect();
            let ttl = lookup.as_lookup().record_iter().next().map(|r| r.ttl()).unwrap_or(0);
            Ok(ProbeContent::Dns(DnsContent {
                qtype,
                server_ip,
                ttl,
                cname: String::new(),
                answer: answer.join("\n"),
            }))
        }
        "TXT" => {
            let lookup = resolver.txt_lookup(domain).await?;
            let answer: Vec<String> = lookup
                .iter()
                .map(|txt| {
                    txt.txt_data()
                        .iter()
                        .map(|b| String::from_utf8_lossy(b))
                        .collect::<Vec<_>>()
                        .join("")
                })
                .collect();
            let ttl = lookup.as_lookup().record_iter().next().map(|r| r.ttl()).unwrap_or(0);
            Ok(ProbeContent::Dns(DnsContent {
                qtype,
                server_ip,
                ttl,
                cname: String::new(),
                answer: answer.join("\n"),
            }))
        }
        _ => {
            let lookup = resolver.lookup(
                domain,
                hickory_resolver::proto::rr::RecordType::A,
            ).await?;
            let answer: Vec<String> = lookup
                .record_iter()
                .map(|r| format!("{:?}", r))
                .collect();
            let ttl = lookup.record_iter().next().map(|r| r.ttl()).unwrap_or(0);
            Ok(ProbeContent::Dns(DnsContent {
                qtype,
                server_ip,
                ttl,
                cname: String::new(),
                answer: answer.join("\n"),
            }))
        }
    }
}
