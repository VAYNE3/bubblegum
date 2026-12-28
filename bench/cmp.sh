# cmp.sh MODEL NAME : word error rate on every held-out set, whole-file and live
cd "$(dirname "$0")/.."; B=$TMPDIR/target-bench2/release/bench
for m in file live; do for s in spont read radio cs; do
 [ $1 = models/fa.tzf ] && [ -s data/out/$2.$s.$m.txt ] || $B $1 models/silero_vad.onnx $m 4 data/$s.list > data/out/$2.$s.$m.txt 2>/dev/null
 .venv/bin/python data/score.py data/$s.ref data/out/$2.$s.$m.txt; done; done
