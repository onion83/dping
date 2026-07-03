# Fish completions for dping-server (and aliases)
# Generated from clap argument definitions
#
# To add aliases: append to the _cmds list below, e.g.:
#   set _cmds $cmds dping-server-dev dping-server-local

set _cmds dping-server dping-server-dev

for cmd in $_cmds
    # Disable file completions by default
    complete -c $cmd -f

    # Options
    complete -c $cmd -s c -l config -d 'Configuration file (YAML)' -r
    complete -c $cmd -l probe-port -d 'Probe server port(s) (comma separated, default: 6666)'
    complete -c $cmd -l speedtest-port -d 'Speedtest server port(s) (comma separated, default: 6667)'
    complete -c $cmd -l network-bind-ip -d 'Network bind IP address(es) (comma separated)'
    complete -c $cmd -l network-bind-interface -d 'Network bind interface(s) (comma separated)'
end
