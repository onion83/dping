use super::ProbeParams;
use dping::proto::{DnsContent, ProbeContent};
use hickory_resolver::config::{NameServerConfig, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::rdata::*;
use hickory_resolver::proto::rr::{RData, RecordType};
use hickory_resolver::TokioResolver;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let domain = &params.target;
    let server_ip = params.dns.clone().unwrap_or_default();

    let resolver: TokioResolver = if !server_ip.is_empty() {
        // Explicit DNS server specified
        let ip: std::net::IpAddr = server_ip.parse()
            .map_err(|e| anyhow::anyhow!("Invalid DNS server IP '{}': {}", server_ip, e))?;
        let config = ResolverConfig::from_parts(None, vec![], vec![NameServerConfig::udp_and_tcp(ip)]);
        TokioResolver::builder_with_config(config, TokioRuntimeProvider::default()).build()?
    } else {
        // Default: use system resolver
        TokioResolver::builder_tokio()?.build()?
    };

    let qtype_str = params.qtype.to_uppercase();
    let qtype = parse_record_type(&qtype_str);

    let lookup = resolver.lookup(domain, qtype).await?;

    // Collect CNAME records and final answer records separately
    let mut cnames: Vec<String> = Vec::new();
    let mut answers: Vec<String> = Vec::new();
    let mut ttl: u32 = 0;

    for record in lookup.answers() {
        ttl = record.ttl;
        let rtype = record.record_type();
        let data = &record.data;

        match rtype {
            RecordType::CNAME => {
                if let RData::CNAME(CNAME(cname)) = data {
                    cnames.push(cname.to_string());
                }
            }
            _ => {
                let formatted = format_rdata(data);
                if !formatted.is_empty() {
                    answers.push(formatted);
                }
            }
        }
    }

    // If the query type itself is CNAME, move cnames into answers
    if qtype == RecordType::CNAME && answers.is_empty() && !cnames.is_empty() {
        answers = cnames.clone();
        cnames.clear();
    }

    Ok(ProbeContent::Dns(DnsContent {
        qtype: qtype_str,
        server_ip,
        ttl,
        cname: cnames.join("\n"),
        answer: answers.join("\n"),
    }))
}

fn parse_record_type(qtype: &str) -> RecordType {
    match qtype.to_uppercase().as_str() {
        "A" => RecordType::A,
        "AAAA" => RecordType::AAAA,
        "CNAME" => RecordType::CNAME,
        "MX" => RecordType::MX,
        "TXT" => RecordType::TXT,
        "NS" => RecordType::NS,
        "SOA" => RecordType::SOA,
        "SRV" => RecordType::SRV,
        "PTR" => RecordType::PTR,
        "CAA" => RecordType::CAA,
        "HTTPS" => RecordType::HTTPS,
        "SVCB" => RecordType::SVCB,
        "ANY" => RecordType::ANY,
        _ => RecordType::A,
    }
}

fn format_rdata(data: &RData) -> String {
    match data {
        RData::A(a) => a.0.to_string(),
        RData::AAAA(aaaa) => aaaa.0.to_string(),
        RData::MX(mx) => format!("{} {}", mx.preference, mx.exchange),
        RData::TXT(txt) => txt
            .txt_data
            .iter()
            .map(|b| String::from_utf8_lossy(b).to_string())
            .collect::<Vec<_>>()
            .join(""),
        RData::NS(ns) => ns.0.to_string(),
        RData::SOA(soa) => format!(
            "{} {} {} {} {} {} {}",
            soa.mname,
            soa.rname,
            soa.serial,
            soa.refresh,
            soa.retry,
            soa.expire,
            soa.minimum
        ),
        RData::SRV(srv) => format!(
            "{} {} {} {}",
            srv.priority,
            srv.weight,
            srv.port,
            srv.target
        ),
        RData::PTR(ptr) => ptr.0.to_string(),
        RData::CAA(caa) => format!("{} {}", caa.tag, String::from_utf8_lossy(&caa.value)),
        RData::CNAME(cname) => cname.0.to_string(),
        _ => format!("{:?}", data),
    }
}
