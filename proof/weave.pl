# Writes one file of the proof crate: a file of src/ as it is, with contracts put into it.
# usage: perl weave.pl SOURCE CONTRACTS [FROM TO] > MODULE.rt
#
# The contracts' file has entries that are apart by an empty line. The first line of each is a line of the source, without
# its indentation and its ` {`, that has to be there once. The other lines are put after it: a function's clauses before
# its `{`, or before its `;` in a trait, and a struct's ghost fields before its `}`. Lines that start with `--` are comments.
# Nothing of the source is left out or changed but its tests, so what is proved is about the code that rustc compiles.
#
# The line `#[partial]` goes before a struct instead: its derived functions aren't proved to end and not to panic.
#
# Where methods of two types look the same, `impl TYPE: ` before the line says which.
#
# A line that rustfmt cuts into several is still one here.
#
# The entry `only` is for a module of which not everything is proved: its other lines name the items to take.
#
# With FROM, which has to be in one place, that is replaced by TO, for a proof that has to fail.
use strict; use warnings;
my ($source, $contracts, $from, $to) = @ARGV;
sub text { my $f = shift; local $/; open my $h, '<', $f or die "$f: $!\n"; my $t = <$h>; $t // '' }
my $code = text($source);
$code =~ s/^#\[cfg\(test\)\]\nmod tests \{\n.*?^\}\n//ms;
if (-e $contracts && text($contracts) =~ /^only\n((?:.+\n)+)/m) {
    my $taken = '';
    for my $item (split /\n/, $1) {
        $code =~ /((?:^(?:\/\/\/|#\[)[^\n]*\n)*^\Q$item\E(?:[^\n]*;\n| \{\n.*?^\}\n))/ms or die "$contracts: no '$item'\n";
        $taken .= "$1\n";
    }
    $code = $taken;
}
if (defined $from) {
    my $count = () = $code =~ /\Q$from\E/g;
    $count == 1 or die "$source: '$from' is in $count places\n";
    $code =~ s/\Q$from\E/$to/;
}
my $ghosts = '';
for my $entry (split /\n(?:[ \t]*\n)+/, -e $contracts ? text($contracts) : '') {
    my @lines = grep { !/^--/ && /\S/ } split /\n/, $entry;
    next unless @lines;
    my $head = shift @lines;
    next if $head eq 'only';
    if ($head =~ /^ghost \{/) { $ghosts .= join('', map "$_\n", $head, @lines); next }
    my $partial = grep { $_ eq '#[partial]' } @lines;
    my $added = join '', map "$_\n", grep { $_ ne '#[partial]' } @lines;
    if ($head =~ /;$/) { # a trait's method
        chomp $added;
        my $count = $code =~ s/^([ ]*)\Q@{[substr $head, 0, -1]}\E;$/$1@{[substr $head, 0, -1]}\n$added;/mg;
        $count == 1 or die "$contracts: '$head' is in $count places\n";
        next;
    }
    if ($head =~ s/^(impl .*?): //) { # that method of this one
        my $impl = $1;
        $code =~ s/^(\Q$impl\E \{\n(?:(?!^\}).*\n)*?)([ ]+)\Q$head\E \{$/$1$2$head\n$added$2\{/m
            or die "$contracts: '$head' is not in '$impl'\n";
        next;
    }
    if ($head =~ /^(.*?fn \w+)\((.*?)\)((?: -> .*)?)$/ && $code !~ /^[ ]*\Q$head\E \{$/m) { # one that rustfmt has on several lines
        my ($name, $given, $back) = ($1, join(',\\s+', map quotemeta, split /, /, $2), $3);
        $code =~ s/^([ ]*)(\Q$name\E\(\n\s+$given,\n\s*\)\Q$back\E) \{$/$1$2\n$added$1\{/m
            or die "$contracts: '$head' is in no place\n";
        next;
    }
    my $count = () = $code =~ /^[ ]*\Q$head\E \{$/mg;
    $count == 1 or die "$contracts: '$head' is in $count places\n";
    if ($head =~ /\bstruct\b/) {
        $code =~ s/^(\Q$head\E \{\n.*?)^\}/$1$added}/ms or die "$contracts: '$head' has no end\n";
        $code =~ s/^((?:#\[[^\n]*\n)*\Q$head\E \{)$/#[partial]\n$1/m if $partial;
    } else {
        $code =~ s/^([ ]*)\Q$head\E \{$/$1$head\n$added$1\{/m;
    }
}
my $inner = '';
$inner .= $1 while $code =~ s/\A(\/\/!.*\n|\s*\n)//;
print $inner, "#![dialect(Rust)]\n\n", $ghosts, $code;
