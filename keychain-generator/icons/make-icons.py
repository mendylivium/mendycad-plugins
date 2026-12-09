import sys, os
from PIL import Image, ImageDraw, ImageFont, ImageFilter, ImageChops
D=sys.argv[1]; out=os.path.join(D,"icons"); os.makedirs(out,exist_ok=True)
S=512
RED=(229,57,53,255); WHITE=(250,250,250,255); DARK=(150,30,28,255)
def keychain(text, font, ring, name, size=230):
    f=ImageFont.truetype(os.path.join(D,"fonts",font), size)
    m=Image.new("L",(S,S),0); d=ImageDraw.Draw(m)
    bb=d.textbbox((0,0),text,font=f); w,h=bb[2]-bb[0],bb[3]-bb[1]
    x=(S-w)/2-bb[0]+(30 if ring else 0); y=(S-h)/2-bb[1]
    d.text((x,y),text,font=f,fill=255)
    plate=m.filter(ImageFilter.MaxFilter(41)).filter(ImageFilter.GaussianBlur(6)).point(lambda v:255 if v>100 else 0)
    if ring:
        pb=plate.getbbox(); cy=(pb[1]+pb[3])//2; cx=pb[0]
        pd=ImageDraw.Draw(plate); pd.ellipse([cx-110,cy-70,cx+30,cy+70],fill=255)
        pd.rectangle([cx-40,cy-70,cx+40,cy+70],fill=255)
        hole=(cx-40,cy)
    img=Image.new("RGBA",(S,S),(0,0,0,0))
    side=Image.new("RGBA",(S,S),DARK); img.paste(side,(0,14),ImageChops.offset(plate,0,0))
    img.paste(Image.new("RGBA",(S,S),RED),(0,0),plate)
    sh=Image.new("RGBA",(S,S),(120,120,120,255)); img.paste(sh,(0,8),m)
    img.paste(Image.new("RGBA",(S,S),WHITE),(0,0),m)
    if ring:
        dd=ImageDraw.Draw(img); r=34; dd.ellipse([hole[0]-r,hole[1]-r,hole[0]+r,hole[1]+r],fill=(0,0,0,0))
    bb=img.getbbox(); img=img.crop(bb)
    s=max(img.size); c=Image.new("RGBA",(s,s),(0,0,0,0)); c.paste(img,((s-img.width)//2,(s-img.height)//2))
    c=c.resize((128,128),Image.LANCZOS); c.save(os.path.join(out,name)); print(name)
fonts=[("Coiny","Coiny-Regular.ttf"),("Chewy","Chewy-Regular.ttf"),("Lilita One","LilitaOne-Regular.ttf"),("Bungee","Bungee-Regular.ttf"),("Pacifico","Pacifico-Regular.ttf"),("Rubik Mono One","RubikMonoOne-Regular.ttf")]
for n,f in fonts:
    keychain("Ab",f,False,"font-"+f.split("-")[0].lower()+".png", 200 if n!="Rubik Mono One" else 150)
keychain("Hi","Coiny-Regular.ttf",True,"keychain-generator.png",220)
