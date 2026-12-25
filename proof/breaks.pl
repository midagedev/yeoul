# Puts the ways to break the code that a file lists into as few crates as can be: perl breaks.pl SRC BROKEN FOLDER
#
# A function is proved from its own body and the contracts of others, so one that is broken leaves the others as they were,
# and a crate can have one in each. FOLDER gets a file for each crate, with lines MODULE@@FROM@@TO@@FUNCTION. What isn't in a
# function has its module for itself, and `*` for FUNCTION. The prover prints 100 errors and only counts the rest, so a crate has
# no more than MOST.
use strict; use warnings;
my ($src, $broken, $folder) = @ARGV;
use constant MOST => 60;
my (@crates, %code);
open my $h, '<', $broken or die "$broken: $!\n";
while (my $line = <$h>) {
    chomp $line;
    next if $line eq '' || $line =~ /^#/;
    my @parts = split /@@/, $line, -1;
    @parts == 3 or die "$broken: this isn't MODULE\@\@FROM\@\@TO: $line\n";
    my ($module, $from, $to) = @parts;
    $from ne '' && $from ne $to or die "$broken: this changes nothing: $line\n";
    my $code = $code{$module} //= do {
        my ($file) = grep { -f } "$src/$module.rs", "$src/term/$module.rs" or die "$broken: no module '$module'\n";
        local $/; open my $f, '<', $file or die "$file: $!\n"; <$f>
    };
    my $at = index $code, $from;
    $at >= 0 or die "$broken: '$from' is not in $module\n";
    index($code, $from, $at + 1) < 0 or die "$broken: '$from' is in $module more than once\n";
    my $before = substr $code, 0, $at;
    my $function = '*';
    $function = $2 if $before =~ /.*^( *)(?:pub(?:\(\w+\))? )?(?:const )?fn (\w+)(?!.*^\1\})/ms;
    my $n = 0;
    $n++ while @{$crates[$n] // []} >= MOST
        || grep { $_->[0] eq $module && ($_->[1] eq $function || $_->[1] eq '*' || $function eq '*') } @{$crates[$n]};
    push @{$crates[$n]}, [$module, $function, $line];
}
for my $n (0 .. $#crates) {
    open my $out, '>', "$folder/$n" or die "$folder/$n: $!\n";
    print $out "$_->[2]\@\@$_->[1]\n" for @{$crates[$n]};
}
