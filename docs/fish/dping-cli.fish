# Fish completions for dping-cli (and aliases)
# Generated from clap argument definitions
#
# To add aliases: append to the _cmds list below, e.g.:
#   set _cmds $cmds dping-cli-dev dping-cli-local

set _cmds dping-cli dping-cli-dev

for cmd in $_cmds
    # Disable file completions by default
    complete -c $cmd -f

    # Global options
    complete -c $cmd -s c -l config -d 'Configuration file (YAML)' -r

    # Subcommands
    complete -c $cmd -n '__fish_use_subcommand' -a probe -d 'Run network probes (ping, tcping, httping, httpcheck, dns, mtr, sslinfo)'
    complete -c $cmd -n '__fish_use_subcommand' -a speedtest -d 'Run speedtest'
    complete -c $cmd -n '__fish_use_subcommand' -a unlock -d 'Run media unlock detection'

    # --- probe subcommand ---
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l endpoint -d 'Probe server endpoint(s) (comma separated)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l type -d 'Probe type' -xa 'ping tcping httping httpcheck dns mtr sslinfo'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l target -d 'Target (hostname, IP, or URL)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l port -d 'Port number (default: 80)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l inet -d 'IP version' -xa 'ipv4 ipv6 auto'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l timeout -d 'Timeout in milliseconds (default: 1000)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l count -d 'Number of probes (default: 10)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l interval -d 'Interval between probes in ms (default: 500)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l sequence -d 'Execution order' -xa 'order parallel'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l tcping-mode -d 'TCP mode for tcping' -xa 'syn full'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l ping-mode -d 'Ping mode' -xa 'os native'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l method -d 'HTTP method (httping only)' -xa 'GET POST'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l http-domain -d 'HTTP domain for Host header (httping only)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l path -d 'HTTP path (httping only)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l ua -d 'User agent preset' -xa 'chrome safari ie'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l ssl -d 'Use SSL/TLS (httping only)' -xa 'true false'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l qtype -d 'DNS query type (dns only)' -xa 'A AAAA CNAME MX NS SOA TXT SRV CAA'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l dns -d 'DNS server address (dns only)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l load-type -d 'Load type for httpload' -xa 'download upload'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l coroutine -d 'Concurrent connections for httpload (default: 5)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l httpload-preset -d 'Httpload preset URLs' -xa 'cn cb'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l tags -d 'Filter endpoints by tags (comma-separated, AND logic)'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l enc -d 'Encryption key for secure communication'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l request-method -d 'Request method for probe API' -xa 'get post'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l view -d 'View mode' -xa 'simple tui json'
    complete -c $cmd -n '__fish_seen_subcommand_from probe' -l debug -d 'Enable debug output'

    # --- speedtest subcommand ---
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l endpoint -d 'Speedtest server endpoint(s) (comma separated)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l mode -d 'Test mode' -xa 'tcp udp'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l bidir -d 'Direction' -xa 'dl ul both pair'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l dl-concurrency -d 'Download concurrency (default: 5)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l ul-concurrency -d 'Upload concurrency (default: 5)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l dl-timeout -d 'Download test duration in seconds (default: 10)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l ul-timeout -d 'Upload test duration in seconds (default: 10)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l sequence -d 'Execution order' -xa 'order parallel'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l inet -d 'IP version for domain resolution' -xa 'ipv4 ipv6'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l data -d 'Data pattern' -xa 'random zero'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l tags -d 'Filter endpoints by tags (comma-separated, AND logic)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l tcp-packet-size -d 'TCP packet/chunk size (e.g. 64KB, 1MB)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l udp-packet-size -d 'UDP packet payload size (e.g. 1472 for MTU-safe)'
    complete -c $cmd -n '__fish_seen_subcommand_from speedtest' -l debug -d 'Enable debug output'

    # --- unlock subcommand ---
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l endpoint -d 'Probe server endpoint(s) (comma separated)'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l platform -d 'Platforms to check (comma separated)'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l platform-group -d 'Platform groups' -xa 'video tv music anime sports gaming ai global hk tw jp kr na sa eu af sea oceania all'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l region -d 'Regions to check (comma separated)' -xa 'hk tw jp kr na sa eu af sea oceania'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l coroutine -d 'Number of concurrent coroutines (default: 10)'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l timeout -d 'Timeout for each test in seconds (default: 15)'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l tags -d 'Filter endpoints by tags (comma-separated, AND logic)'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l enc -d 'Encryption key for secure communication'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l view -d 'View mode' -xa 'simple tui json'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l debug -d 'Enable debug output'
    complete -c $cmd -n '__fish_seen_subcommand_from unlock' -l list-platform -d 'List all supported platforms'
end
