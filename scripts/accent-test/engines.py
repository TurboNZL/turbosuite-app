def off(rec):
    def f(a): s=rec.create_stream(); s.accept_waveform(16000,np.concatenate([a,np.zeros(4800,'float32')])); rec.decode_stream(s); return s.result.text
    return f
T=4
from vosk import Model,KaldiRecognizer,SetLogLevel; SetLogLevel(-1)
def vosk(d):
    m=Model(d)
    def f(a):
        r=KaldiRecognizer(m,16000); r.AcceptWaveform((a*32767).astype('<i2').tobytes()+b'\0'*16000); return json.loads(r.FinalResult())['text']
    return f
d=lambda p:glob.glob(p)[0]
H={}
H['vosk small']=report('Vosk small (40 MB, now)',vosk('../wake/vosk-model-small-en-us-0.15'))

k=d('sherpa*kroko*')
kr=so.OnlineRecognizer.from_transducer(tokens=k+'/tokens.txt',encoder=k+'/encoder.onnx',decoder=k+'/decoder.onnx',joiner=k+'/joiner.onnx',num_threads=T)
def online(a):
    s=kr.create_stream(); s.accept_waveform(16000,np.concatenate([a,np.zeros(12000,'float32')])); s.input_finished()
    while kr.is_ready(s): kr.decode_stream(s)
    return kr.get_result(s)
report('Kroko streaming (57 MB)',online)
m=d('sherpa*parakeet_tdt_ctc*'); report('Parakeet 110M (104 MB)',off(so.OfflineRecognizer.from_nemo_ctc(model=m+'/model.int8.onnx',tokens=m+'/tokens.txt',num_threads=T)))
m=d('sherpa*moonshine-base*'); report('Moonshine base v2 (111 MB)',off(so.OfflineRecognizer.from_moonshine_v2(encoder=m+'/encoder_model.ort',decoder=m+'/decoder_model_merged.ort',tokens=m+'/tokens.txt',num_threads=T)))
m=d('sherpa*whisper-base*'); report('Whisper base (161 MB)',off(so.OfflineRecognizer.from_whisper(encoder=m+'/base.en-encoder.int8.onnx',decoder=m+'/base.en-decoder.int8.onnx',tokens=m+'/base.en-tokens.txt',num_threads=T)))
m=d('sherpa*tdt-0.6b-v2*'); report('Parakeet 0.6B (482 MB)',off(so.OfflineRecognizer.from_transducer(encoder=m+'/encoder.int8.onnx',decoder=m+'/decoder.int8.onnx',joiner=m+'/joiner.int8.onnx',tokens=m+'/tokens.txt',num_threads=T,model_type='nemo_transducer')))
