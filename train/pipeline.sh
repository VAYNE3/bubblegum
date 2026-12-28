cd "$(dirname "$0")"; P=../.venv/bin/python; D=../data/ney/train
run(){ $P align.py train ../models/fa.tzf; $P align.py train ../models/fa.tzf 16; }
run
while [ "$(ls $D/*.lab.json | wc -l)" -lt 6 ] || pgrep -f label.py >/dev/null; do sleep 10; done
run; echo ALIGNED; ls $D | grep -c ali
$P train.py ../ck/a 1 8e-4
