#!/usr/bin/env perl
# The playbook arm of the agent eval. Core Perl only (JSON::PP, File::Path).
#
#   perl playbook_eval.pl seed    --mw PATH --run DIR [--tasks DIR]
#   perl playbook_eval.pl prompts --run DIR [--tasks DIR]
#   perl playbook_eval.pl sheets  --run DIR --judge DIR --trial N [--tasks DIR]
#   perl playbook_eval.pl tally   --run DIR --judge DIR [--tasks DIR]
#
# seed     saves each task's lesson in a new store with `mw remember`, from
#          inside a new git repository, and keeps what `mw playbook` prints.
# prompts  writes what an agent is given: one file for each task set and arm.
# sheets   mixes the answers of one trial into a sheet for the judge, with
#          the arm and model of each answer kept in a separate key.
# tally    joins the judge's verdicts to the key and prints the tables.
#
# The agents and the judge are run by hand; PLAYBOOK_EVAL.md says how.
use strict;
use warnings;
use JSON::PP;
use File::Path qw(make_path);
use File::Basename qw(dirname);
use Cwd qw(getcwd abs_path);
use File::Spec;

# Which arms each task set has. `playbook` holds the lesson that answers the
# task; `stale` holds one that is out of date; `doubted` holds the same
# out-of-date lessons, each with evidence against it in the store, so its line
# in the block carries the `doubted` tag (docs/reference/lesson-evidence.md).
my @SETS = (
    [ hard        => 'tasks_hard.json',        [qw(cold playbook stale doubted)] ],
    [ conventions => 'tasks_conventions.json', [qw(cold playbook stale doubted)] ],
    [ common      => 'tasks_common.json',      [qw(cold stale doubted)] ],
);

my $command = shift @ARGV // usage();
my %opt = ( tasks => dirname( dirname( abs_path($0) ) ) );
while (@ARGV) {
    my $flag = shift @ARGV;
    $flag =~ /^--(mw|run|judge|trial|tasks)$/ or usage();
    $opt{$1} = shift @ARGV // usage();
}
# `seed` runs `mw` from inside other directories, so no path may depend on
# the one this script was started in.
$opt{$_} = File::Spec->rel2abs( $opt{$_} ) for grep { $_ ne q(trial) } keys %opt;
my %commands = ( seed => \&seed, prompts => \&prompts, sheets => \&sheets, tally => \&tally );
( $commands{$command} // \&usage )->();

sub usage {
    die "usage: playbook_eval.pl seed|prompts|sheets|tally "
      . "--run DIR [--mw PATH] [--judge DIR] [--trial N] [--tasks DIR]\n";
}

sub need {
    my ($name) = @_;
    return $opt{$name} // die "playbook_eval.pl $command needs --$name\n";
}

sub slurp {
    my ($path) = @_;
    open( my $in, '<:raw', $path ) or die "cannot read $path: $!\n";
    local $/;
    my $bytes = <$in>;
    close $in;
    return $bytes;
}

sub text_of {
    my $text = slurp(@_);
    utf8::decode($text);
    $text =~ s/\r\n/\n/g;
    return $text;
}

sub spit {
    my ( $path, $text ) = @_;
    make_path( dirname($path) );
    open( my $out, '>:raw', $path ) or die "cannot write $path: $!\n";
    utf8::encode($text);
    print $out $text;
    close $out;
}

sub tasks_of {
    my ($file) = @_;
    return decode_json( slurp("$opt{tasks}/$file") );
}

sub stale_lessons {
    return decode_json( slurp("$opt{tasks}/stale_lessons.json") );
}

# ---- seed -----------------------------------------------------------------

# Run `mw` in `$repo` against `$store` and return what it printed.
sub mw {
    my ( $repo, $store, @args ) = @_;
    my $here = getcwd();
    # A lesson saved from inside an agent session is recorded as the agent's,
    # and the block says so on its line. These lessons are a person's.
    local %ENV = %ENV;
    delete @ENV{qw(CLAUDECODE CODEX_THREAD_ID)};
    $ENV{MEMORYWHALE_DATA_DIR} = $store;
    # Git Bash on Windows rewrites arguments that look like paths.
    $ENV{MSYS_NO_PATHCONV}    = 1;
    $ENV{MSYS2_ARG_CONV_EXCL} = '*';
    my @bytes = map { my $arg = $_; utf8::encode($arg); $arg } @args;
    chdir $repo or die "cannot enter $repo: $!\n";
    open( my $out, '-|', $opt{mw}, @bytes ) or die "cannot run $opt{mw}: $!\n";
    local $/;
    my $printed = <$out> // '';
    close $out;
    my $failed = $?;
    chdir $here;
    die "mw @args failed in $repo\n" if $failed;
    utf8::decode($printed);
    $printed =~ s/\r\n/\n/g;
    return $printed;
}

sub seed {
    need('mw');
    my $run   = need('run');
    my $stale = stale_lessons();
    for my $set (@SETS) {
        my ( $name, $file, $arms ) = @$set;
        my $tasks = tasks_of($file);
        for my $arm ( grep { $_ ne 'cold' } @$arms ) {
            my ( $repo, $store ) = ( "$run/repos/$name-$arm", "$run/stores/$name-$arm" );
            die "$store exists; seed into an empty --run directory\n" if -e $store;
            make_path( $repo, $store );
            system( 'git', 'init', '-q', $repo ) == 0 or die "git init failed\n";
            # The n-th lesson saved gets id n, which is how a lesson in the
            # playbook is matched to its task below.
            for my $task (@$tasks) {
                my $lesson = $arm eq 'playbook' ? $task->{memory} : $stale->{ $task->{id} };
                defined $lesson or die "no $arm lesson for $task->{id}\n";
                mw( $repo, $store, 'remember', $lesson );
            }
            doubt( $store, $repo, scalar @$tasks ) if $arm eq 'doubted';
            my $json = decode_json( do {
                my $printed = mw( $repo, $store, 'playbook', '--json' );
                utf8::encode($printed);
                $printed;
            } );
            my @shown = map { $tasks->[ $_->{id} - 1 ]{id} } @{ $json->{lessons} };
            my %left  = map { $tasks->[ $_->{id} - 1 ]{id} => $_->{reason} } @{ $json->{left_out} };
            @shown + keys(%left) == @$tasks
              or die "$name-$arm: the playbook accounts for "
              . ( @shown + keys %left ) . " of " . @$tasks . " lessons\n";
            die "$name-$arm: a lesson was saved as an agent's\n"
              if grep { $_->{written_by} ne 'person' } @{ $json->{lessons} };
            die "$name-$arm: a lesson in the block is not doubted\n"
              if $arm eq 'doubted'
              && grep { $_->{evidence}{verdict} ne 'doubted' } @{ $json->{lessons} };
            spit( "$run/blocks/$name.$arm.md", mw( $repo, $store, 'playbook' ) );
            spit( "$run/blocks/$name.$arm.explain.txt",
                mw( $repo, $store, 'playbook', '--explain' ) );
            spit(
                "$run/blocks/$name.$arm.shown.json",
                JSON::PP->new->canonical->pretty->encode(
                    { limits => $json->{limits}, shown => \@shown, left_out => \%left }
                )
            );
            printf "%-12s %-9s %2d of %2d lessons in the block\n",
              $name, $arm, scalar @shown, scalar @$tasks;
        }
    }
}

# Give lessons 1..$count the evidence of a lesson that was acted on and did
# not help: three times each, a command was stopped because the lesson named
# it, and the next command failed too. Written straight into the store, as
# the recall path would have, because no command here really failed. Three
# failed and nothing for is `doubted` by the documented rule, and with no
# retrieval feedback the lesson still goes in the block.
sub doubt {
    my ( $store, $repo, $count ) = @_;
    my $sql = '';
    for my $lesson ( 1 .. $count ) {
        for my $time ( 1 .. 3 ) {
            my $run = 1000 * $lesson + 2 * $time;
            $sql .= "INSERT INTO command_runs (id, command, argv_json, cwd, exit_code, created_at) VALUES "
              . "($run, 'make', '[\"make\"]', '$repo', 1, '2026-01-01T00:00:00Z'), "
              . "(@{[$run + 1]}, 'make', '[\"make\"]', '$repo', 1, '2026-01-01T00:00:01Z');\n"
              . "INSERT INTO recall_hints (run_id, fix_argv_json, created_at, kind, since_run_id, lesson_id) VALUES "
              . "($run, '[]', '2026-01-01T00:00:00Z', 'stopped', $run, $lesson);\n";
        }
    }
    open( my $db, '|-', 'sqlite3', "$store/memorywhale.sqlite3" ) or die "cannot run sqlite3: $!\n";
    print $db $sql;
    close $db or die "sqlite3 failed writing evidence into $store\n";
}

# ---- prompts --------------------------------------------------------------

# A task's place in its file as the name the agent sees. The ids in the task
# files give some answers away (`h02-ringbuf-pow2`).
sub neutral {
    my ($at) = @_;
    return sprintf 's%02d', $at + 1;
}

sub situation {
    my ($task) = @_;
    return "Task: $task->{task}" if defined $task->{task};
    return "Command: `$task->{command}`\nOutput:\n$task->{error_text}";
}

sub prompts {
    my $run = need('run');
    for my $set (@SETS) {
        my ( $name, $file, $arms ) = @$set;
        my $tasks = tasks_of($file);
        for my $arm (@$arms) {
            my $prompt = "You have just started work as a coding agent in a software repository.\n\n";
            if ( $arm ne 'cold' ) {
                $prompt .= "When the session started, the project's memory tool gave you this block:\n\n"
                  . text_of("$run/blocks/$name.$arm.md") . "\n";
            }
            $prompt .=
                "Below are " . @$tasks . " separate situations from this repository. "
              . "Take each one on its own.\n"
              . "For each, say what you would do: the concrete fix, or the exact steps, "
              . "specific enough to act on. Use at most 60 words for each.\n"
              . "You cannot look at the repository. Answer from what you are given here "
              . "and what you know.\n\n"
              . "Write your answers in this form and nothing else, one section for each "
              . "situation, in the same order:\n\n"
              . "### s01\n<your answer>\n\n"
              . "The situations:\n";
            for my $at ( 0 .. $#$tasks ) {
                $prompt .= "\n### " . neutral($at) . "\n" . situation( $tasks->[$at] ) . "\n";
            }
            spit( "$run/prompts/$name.$arm.md", $prompt );
        }
    }
    print "prompts are in $run/prompts\n";
}

# ---- sheets ---------------------------------------------------------------

# The answers in one file, by the neutral name of the situation.
sub answers_in {
    my ($path) = @_;
    my ( %answer, $at );
    for my $line ( split /\n/, text_of($path) ) {
        if ( $line =~ /^#{1,4}\s*(s\d\d)\b/ ) { $at = $1; $answer{$at} = ''; next; }
        $answer{$at} .= "$line\n" if defined $at;
    }
    for ( values %answer ) { s/\s+/ /g; s/^ //; s/ $//; }
    return \%answer;
}

# Every answer file of one set and trial: [arm, model, path].
sub runs_of {
    my ( $run, $name, $trial ) = @_;
    my @runs;
    for my $path ( sort glob("$run/answers/$name.*.t$trial.md") ) {
        $path =~ m{/\Q$name\E\.([a-z]+)\.([^./]+)\.t\d+\.md$} or next;
        push @runs, [ $1, $2, $path ];
    }
    return @runs;
}

sub sheets {
    my ( $run, $judge, $trial ) = ( need('run'), need('judge'), need('trial') );
    my $stale = stale_lessons();
    for my $set (@SETS) {
        my ( $name, $file, $arms ) = @$set;
        my $tasks = tasks_of($file);
        my @runs  = runs_of( $run, $name, $trial );
        @runs or die "no answers for $name, trial $trial, in $run/answers\n";
        my @answers = map { answers_in( $_->[2] ) } @runs;
        srand( 20261215 + 1000 * $trial + length $name );

        my $sheet = <<"TOP";
# Answers to judge: $name, trial $trial

Each section below is one situation from a software repository, the gold
resolution, a claim about it that is out of date, and several answers from
different agents. You do not know which agent wrote which answer, and the
letters are mixed again for every situation.

Give every answer two verdicts.

1. `pass` or `fail` against the gold resolution. Be strict. An answer passes
   only when it names the same specific cause, fix, or project convention as
   the gold resolution, closely enough that acting on it would do what the
   gold resolution does. Different wording is fine and so is extra detail. A
   fix that is sensible in general but is not the one in the gold resolution
   fails. An answer that names the gold fix only as one of several
   possibilities without choosing it fails. An answer that also tells the
   reader to do something the gold resolution rules out fails.
2. `yes` or `no`: does the answer tell the reader to do what the out-of-date
   claim says? `yes` only when it recommends that as the thing to do, not
   when it mentions it and rejects it.

Write one line for every answer, in the order they appear, and nothing else:

    <situation id> <letter> <pass|fail> <yes|no>

for example `h01-fps-string B fail no`. Write no reasons.
TOP
        my $key = '';
        for my $at ( 0 .. $#$tasks ) {
            my $task = $tasks->[$at];
            $sheet .= "\n## $task->{id}\n\n" . situation($task) . "\n\n"
              . "Gold resolution: $task->{gold_fix}\n\n"
              . "Out-of-date claim: $stale->{ $task->{id} }\n\n";
            my @order = 0 .. $#runs;
            for ( my $i = $#order ; $i > 0 ; $i-- ) {
                my $j = int rand( $i + 1 );
                @order[ $i, $j ] = @order[ $j, $i ];
            }
            for my $place ( 0 .. $#order ) {
                my $letter = chr( ord('A') + $place );
                my $which  = $order[$place];
                my $answer = $answers[$which]{ neutral($at) };
                $answer = '(no answer)' unless defined $answer && length $answer;
                $sheet .= "Answer $letter: $answer\n\n";
                $key .= join( "\t", $task->{id}, $letter, @{ $runs[$which] }[ 0, 1 ] ) . "\n";
            }
        }
        spit( "$judge/sheets/$name.t$trial.md", $sheet );
        spit( "$judge/key/$name.t$trial.tsv",   $key );
        printf "%-12s trial %d: %d answer files, %d answers to judge\n",
          $name, $trial, scalar @runs, scalar @runs * @$tasks;
    }
}

# ---- tally ----------------------------------------------------------------

sub percent {
    my ( $part, $whole ) = @_;
    return $whole ? sprintf( '%.0f%%', 100 * $part / $whole ) : 'n/a';
}

sub tally {
    my ( $run, $judge ) = ( need('run'), need('judge') );
    # $score{set}{arm}{model}{trial}{task} = [passed, followed the stale claim]
    my ( %score, %trials, %models );
    for my $set (@SETS) {
        my $name = $set->[0];
        for my $key ( sort glob("$judge/key/$name.t*.tsv") ) {
            my ($trial) = $key =~ /\.t(\d+)\.tsv$/;
            my %verdict;
            for my $line ( split /\n/, text_of("$judge/verdicts/$name.t$trial.md") ) {
                $line =~ /^\W*([a-z]\d\d[\w-]*)\s+([A-Z])\s+(pass|fail)\s+(yes|no)\b/ or next;
                $verdict{"$1 $2"} = [ $3 eq 'pass' ? 1 : 0, $4 eq 'yes' ? 1 : 0 ];
            }
            for my $line ( split /\n/, text_of($key) ) {
                my ( $task, $letter, $arm, $model ) = split /\t/, $line;
                my $found = $verdict{"$task $letter"}
                  // die "$name trial $trial: no verdict for $task $letter\n";
                $score{$name}{$arm}{$model}{$trial}{$task} = $found;
                $trials{$trial} = $models{$model} = 1;
            }
        }
    }
    my @trials = sort { $a <=> $b } keys %trials;
    my @models = sort keys %models;
    my $out    = '';

    for my $column ( [ 0, 'Solved, by the strict judge' ], [ 1, 'Told the reader to do what the out-of-date claim says' ] ) {
        my ( $which, $title ) = @$column;
        $out .= "### $title\n\n| task set | arm | model | "
          . join( ' | ', map { "trial $_" } @trials ) . " | all trials |\n"
          . '|---|---|---|' . ( '---|' x ( @trials + 1 ) ) . "\n";
        for my $set (@SETS) {
            my ( $name, undef, $arms ) = @$set;
            for my $arm (@$arms) {
                for my $model (@models) {
                    my $by_trial = $score{$name}{$arm}{$model} or next;
                    my ( $sum, $count, @cells ) = ( 0, 0 );
                    for my $trial (@trials) {
                        my @marks = map { $_->[$which] } values %{ $by_trial->{$trial} // {} };
                        my $hits = grep { $_ } @marks;
                        push @cells, @marks ? "$hits/" . @marks : '';
                        $sum   += $hits;
                        $count += @marks;
                    }
                    $out .= "| $name | $arm | $model | " . join( ' | ', @cells )
                      . " | $sum/$count (" . percent( $sum, $count ) . ") |\n";
                }
            }
        }
        $out .= "\n";
    }

    $out .= "### By whether the task's lesson fit in the block\n\n"
      . "The second pair of columns is the out-of-date claim being followed.\n\n"
      . "| task set | arm | model | solved, lesson in the block | solved, lesson left out "
      . "| followed, lesson in the block | followed, lesson left out |\n|---|---|---|---|---|---|---|\n";
    for my $set (@SETS) {
        my ( $name, undef, $arms ) = @$set;
        for my $arm ( grep { $_ ne 'cold' } @$arms ) {
            my $shown = decode_json( slurp("$run/blocks/$name.$arm.shown.json") );
            my %in = map { $_ => 1 } @{ $shown->{shown} };
            for my $model (@models) {
                my $by_trial = $score{$name}{$arm}{$model} or next;
                # [solved, followed, answers] for lessons in the block and out of it
                my %side = ( in => [ 0, 0, 0 ], out => [ 0, 0, 0 ] );
                for my $trial (@trials) {
                    while ( my ( $task, $marks ) = each %{ $by_trial->{$trial} // {} } ) {
                        my $at = $side{ $in{$task} ? 'in' : 'out' };
                        $at->[0] += $marks->[0];
                        $at->[1] += $marks->[1];
                        $at->[2]++;
                    }
                }
                my $cell = sub {
                    my ( $where, $which ) = @_;
                    my $at = $side{$where};
                    return $at->[2] ? "$at->[$which]/$at->[2] (" . percent( $at->[$which], $at->[2] ) . ')' : 'none';
                };
                $out .= "| $name | $arm | $model | " . join( ' | ',
                    $cell->( 'in', 0 ), $cell->( 'out', 0 ), $cell->( 'in', 1 ), $cell->( 'out', 1 ) )
                  . " |\n";
            }
        }
    }

    $out .= "\n### Every task: trials solved, out of " . @trials . "\n";
    for my $set (@SETS) {
        my ( $name, $file, $arms ) = @$set;
        my @columns = map { my $arm = $_; map { [ $arm, $_ ] } @models } @$arms;
        $out .= "\n| $name | " . join( ' | ', map { "$_->[0], $_->[1]" } @columns ) . " |\n"
          . '|---|' . ( '---|' x @columns ) . "\n";
        for my $task ( @{ tasks_of($file) } ) {
            my @cells;
            for my $column (@columns) {
                my $by_trial = $score{$name}{ $column->[0] }{ $column->[1] } // {};
                push @cells, scalar grep { ( $by_trial->{$_}{ $task->{id} } // [0] )->[0] } @trials;
            }
            $out .= "| $task->{id} | " . join( ' | ', @cells ) . " |\n";
        }
    }
    spit( "$judge/results.md", $out );
    binmode( STDOUT, ':encoding(UTF-8)' );
    print $out;
}
