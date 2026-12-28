# live4.sh NAME : live accuracy over the held-out Persian sets, four processes at once
cd "$(dirname "$0")/.."; W=$TMPDIR/l4; mkdir -p $W; L=$TMPDIR/target-bench2/release/live
for i in 0 1 2 3; do ( for s in spont read radio; do awk -v i=$i 'NR%4==i' data/$s.list > $W/$s.$i.list; $L models/fa.tzf models/silero_vad.onnx $W/$s.$i.list 4 0 0.1 > $W/$s.$i.txt 2>$W/$s.$i.err; done ) & done; wait
for s in spont read radio; do cat $W/$s.?.txt > data/out/$1.$s.live.txt; for n in base $1; do .venv/bin/python data/score.py data/$s.ref data/out/$n.$s.live.txt; done; done; cat $W/spont.?.err
