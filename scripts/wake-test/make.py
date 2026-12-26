"""Speaks the clips measure.py listens to, with Piper's many voices. Needs piper-tts, numpy, the voices named below, and any long English text as book.txt."""
import wave,random,numpy as np,pickle
from piper import PiperVoice
from piper.config import SynthesisConfig
random.seed(3); np.random.seed(3)
def r16(a,sr):
    n=int(len(a)*16000/sr); return np.interp(np.linspace(0,len(a)-1,n),np.arange(len(a)),a)
vs=[(PiperVoice.load(v+'.onnx'),n) for v,n in [('en_US-libritts_r-medium',904),('en_GB-vctk-medium',109)]]
def say(t):
    v,n=random.choice(vs); c=SynthesisConfig(speaker_id=random.randrange(n),length_scale=random.uniform(.8,1.2))
    ch=list(v.synthesize(t,syn_config=c)); a=np.concatenate([x.audio_float_array for x in ch]); return r16(a,ch[0].sample_rate)
pos=[say('Hey Turbo.') for _ in range(150)]+[say(random.choice(['Hey Turbo, play some music.','Hey Turbo, what time is it?','Hey Turbo, add milk to my tasks.'])) for _ in range(50)]
near=["Hey, Trevor, are you coming?","Hey, turn it down a bit.","The turbo in that car is loud.","Hey, terrible weather today.","Hey Durbin.","Hey, true, but not really.","Say, turbo engines are common.","Hey, Toby, wait for me.","They turned back.","Hey bro, what's up?","Hey, turn left here.","He torpedoed the plan.","A turbine makes power.","Hey Turner, look at this.","Hey, the burger is ready."]
neg=[say(t) for t in near for _ in range(10)]
import re
text=open('book.txt',encoding='utf8').read(); sents=[s.strip() for s in re.split(r'(?<=[.!?])\s+',text.replace('\n',' ')) if 30<len(s)<200]
random.shuffle(sents); talk=[]
sec=0
while sec<3600: a=say(sents.pop()); talk.append(a); sec+=len(a)/16000
pickle.dump((pos,neg,talk),open('clips.pkl','wb')); print(len(pos),len(neg),len(talk),sec)
