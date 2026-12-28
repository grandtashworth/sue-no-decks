# Draws Sue: her poster (assets/sue/sue.png) and the icon. Needs Inkscape and Pillow.
import math,os,pathlib,subprocess,tempfile
ROOT=pathlib.Path(__file__).resolve().parent.parent; os.chdir(tempfile.mkdtemp())
INK='#1b1012'; SKIN='#e9b48c'; SHADE='#c98560'; LIGHT='#f8d5b0'; HAIR='#241518'; HAIRL='#5a3038'; SUIT='#1f5f6b'; SUITD='#123c46'; SUITL='#3c8a92'; RED='#b8321f'; REDD='#7d1d16'; BR='#d6a04a'; BRD='#8a5a22'; BRL='#ffe0a0'; CREAM='#f2dfb4'
def ray(cx,cy,n,r,a,b):
    o=f'<rect width="800" height="1000" fill="{a}"/>'
    for i in range(n):
        t=2*math.pi*i/n; u=t+math.pi/n; o+=f'<path d="M{cx},{cy} L{cx+r*math.cos(t):.0f},{cy+r*math.sin(t):.0f} L{cx+r*math.cos(u):.0f},{cy+r*math.sin(u):.0f}Z" fill="{b}"/>'
    return o
def curl(x,y,r,f=HAIR): return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{f}"/>'
def eye(x,flip):
    s=f'<g transform="translate({x},372) scale({flip},1)">'
    s+=f'<path d="M-40,6 C-26,-22 14,-28 38,-4 C24,20 -18,24 -40,6Z" fill="#fff6e4"/>'
    s+=f'<clipPath id="e{x}"><path d="M-40,6 C-26,-22 14,-28 38,-4 C24,20 -18,24 -40,6Z"/></clipPath><g clip-path="url(#e{x})"><circle cx="0" cy="-3" r="20" fill="#2f8f86"/><circle cx="0" cy="-3" r="11" fill="{INK}"/><path d="M-44,-30 H44 V-12 C14,-24 -20,-18 -44,2Z" fill="{INK}" opacity=".35"/></g>'
    s+=f'<circle cx="{-6*flip}" cy="-10" r="5.5" fill="#fff"/>'
    s+=f'<path d="M-44,9 C-28,-26 16,-34 42,-6 L58,-20 C54,-10 50,-3 44,2 C20,-20 -16,-18 -44,9Z" fill="{INK}"/><path d="M46,-10 L60,-24 M36,-19 L47,-33" stroke="{INK}" stroke-width="4.5" stroke-linecap="round"/>'
    s+=f'<path d="M-34,12 C-14,24 16,20 34,2" stroke="{SHADE}" stroke-width="3" fill="none"/>'
    s+=f'<path d="M-42,-42 C-20,-66 24,-70 54,-46 C24,-58 -16,-54 -42,-42Z" fill="{HAIR}"/></g>'
    return s
def head():
    o=''
    # hair behind
    for x,y,r in [(268,330,62),(258,410,58),(276,480,50),(532,330,62),(544,410,58),(524,480,50),(320,250,72),(480,250,72),(400,222,84),(306,520,30),(498,520,30)]: o+=curl(x,y,r)
    # neck
    o+=f'<path d="M346,500 L340,622 C370,660 430,660 462,622 L454,500Z" fill="{SKIN}"/><path d="M346,520 C380,570 430,566 454,524 L456,566 C420,604 372,596 344,560Z" fill="{SHADE}"/>'
    # face
    o+=f'<path d="M284,330 C282,250 340,222 400,222 C460,222 518,250 516,330 C518,400 506,452 474,494 C448,528 424,546 400,546 C376,546 352,528 326,494 C294,452 282,400 284,330Z" fill="{SKIN}"/>'
    o+=f'<path d="M516,330 C518,400 506,452 474,494 C448,528 424,546 400,546 C392,546 384,544 376,540 C430,524 474,462 484,390 C490,340 488,290 470,246 C500,262 517,290 516,330Z" fill="{SHADE}" opacity=".75"/>'
    o+=f'<path d="M306,318 C304,280 330,256 352,248 C326,280 318,330 322,392 C312,372 306,346 306,318Z" fill="{LIGHT}" opacity=".7"/>'
    o+=f'<ellipse cx="330" cy="436" rx="30" ry="20" fill="{RED}" opacity=".22"/><ellipse cx="470" cy="436" rx="28" ry="20" fill="{RED}" opacity=".28"/>'
    o+=eye(342,-1)+eye(458,1)
    # nose, mouth, beauty mark
    o+=f'<path d="M404,380 C410,410 418,424 414,434 C406,444 392,444 386,436" stroke="{SHADE}" stroke-width="6" fill="none" stroke-linecap="round"/><path d="M390,372 C388,396 388,410 392,424" stroke="{LIGHT}" stroke-width="6" fill="none" stroke-linecap="round"/>'
    o+=f'<path d="M352,478 C372,470 386,462 396,468 C406,462 424,466 452,470 C438,500 416,512 398,512 C378,510 362,498 352,478Z" fill="{RED}"/><path d="M352,478 C374,482 420,486 452,470 C424,480 378,480 352,478Z" fill="{REDD}"/><path d="M350,477 C346,474 344,472 342,466 M452,470 C458,466 462,460 463,454" stroke="{REDD}" stroke-width="4.5" fill="none" stroke-linecap="round"/><path d="M382,496 C394,502 410,500 422,492" stroke="#e8705a" stroke-width="5" fill="none" stroke-linecap="round"/>'
    o+=f'<circle cx="478" cy="462" r="4.5" fill="{INK}"/>'
    # fringe with kiss curls
    o+=f'<path d="M282,346 C268,240 330,196 402,196 C474,196 532,240 518,346 C510,300 490,276 462,268 C474,284 470,302 456,304 C440,304 438,286 448,278 C424,262 402,268 394,282 C404,284 410,296 402,306 C390,314 374,304 378,288 C362,268 330,276 312,296 C296,312 288,328 282,346Z" fill="{HAIR}"/>'
    for d in ['M318,254 C336,232 366,220 394,220','M424,220 C456,224 482,238 498,264','M300,286 C304,272 310,262 316,256','M242,380 C232,410 236,440 250,460','M556,370 C566,400 562,436 550,458']: o+=f'<path d="{d}" stroke="{HAIRL}" stroke-width="9" fill="none" stroke-linecap="round"/>'
    # headphones
    o+=f'<path d="M250,372 C204,60 596,60 550,372" stroke="{INK}" stroke-width="32" fill="none"/><path d="M250,372 C204,60 596,60 550,372" stroke="{BR}" stroke-width="21" fill="none"/><path d="M252,330 C222,84 556,66 546,310" stroke="{BRL}" stroke-width="4" fill="none" opacity=".9"/>'
    # goggles, pushed up
    o+=f'<path d="M258,290 C312,222 488,222 542,290 L544,258 C484,190 316,190 256,258Z" fill="{REDD}"/>'
    for x in (340,460):
        o+=f'<g transform="translate({x},222) rotate({-9 if x<400 else 9})"><ellipse rx="56" ry="42" fill="{BRD}"/><ellipse cy="-3" rx="53" ry="39" fill="{BR}"/><ellipse rx="42" ry="29" fill="{INK}"/><ellipse rx="38" ry="26" fill="#2b9aa0"/><path d="M-32,8 C-24,-20 4,-26 24,-18 C2,-12 -16,0 -22,18Z" fill="#aef0e2" opacity=".85"/><path d="M-44,-20 C-26,-38 10,-42 32,-32" stroke="{BRL}" stroke-width="5" fill="none" stroke-linecap="round"/></g>'
    o+=f'<rect x="386" y="212" width="28" height="13" rx="6" fill="{BRD}"/>'
    for x,f in ((246,-1),(554,1)):
        o+=f'<g transform="translate({x},392)"><ellipse rx="42" ry="66" fill="{INK}"/><ellipse cx="{3*f}" rx="36" ry="59" fill="{RED}"/><ellipse cx="{8*f}" rx="26" ry="45" fill="{BRD}"/><ellipse cx="{8*f}" cy="-2" rx="24" ry="42" fill="{BR}"/><ellipse cx="{8*f}" rx="11" ry="20" fill="{INK}"/><ellipse cx="{8*f}" rx="7" ry="14" fill="#7df0a4"/><path d="M{8*f-15},-26 C{8*f-8},-38 {8*f+6},-40 {8*f+14},-30" stroke="{BRL}" stroke-width="4" fill="none" stroke-linecap="round"/></g>'
    return o
def body():
    o=f'<path d="M60,1000 C70,800 150,690 330,630 L400,690 L470,630 C650,680 740,790 760,1000Z" fill="{INK}"/><path d="M72,1000 C84,806 160,702 332,642 L400,704 L468,642 C642,690 728,800 748,1000Z" fill="{SUIT}"/>'
    o+=f'<path d="M560,676 C680,730 734,830 748,1000 H610 C620,880 606,770 560,676Z" fill="{SUITD}"/><path d="M118,850 C146,768 210,712 300,672" stroke="{SUITL}" stroke-width="12" fill="none" stroke-linecap="round"/>'
    o+=f'<path d="M400,704 V1000" stroke="{SUITD}" stroke-width="10"/>'
    for y in (790,870,950): o+=f'<circle cx="424" cy="{y}" r="11" fill="{BRD}"/><circle cx="423" cy="{y-2}" r="9" fill="{BR}"/>'
    # collar and scarf
    o+=f'<path d="M330,622 L262,668 L330,776 L398,700Z" fill="{SUITL}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/><path d="M470,622 L538,668 L470,776 L402,700Z" fill="{SUIT}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/>'
    o+=f'<path d="M332,606 C370,650 430,650 468,606 L480,640 C440,692 360,692 320,640Z" fill="{RED}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/><path d="M384,664 L352,768 L396,740 L420,784 L426,668Z" fill="{RED}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/><circle cx="403" cy="668" r="21" fill="{REDD}" stroke="{INK}" stroke-width="6"/>'
    # badge: a record with a stroke through it
    o+=f'<g transform="translate(582,836)"><circle r="47" fill="{INK}"/><circle r="41" fill="{CREAM}"/><circle r="30" fill="{INK}"/><circle r="22" fill="none" stroke="#54484a" stroke-width="2"/><circle r="11" fill="{RED}"/><circle r="3" fill="{CREAM}"/></g>'
    return o
def arm():
    # upper arm down at the left edge, forearm straight up, sleeve rolled, fist with a jack plug
    o=f'<path d="M40,1000 C28,880 40,790 84,742 L214,770 C250,850 236,940 220,1000Z" fill="{SUIT}" stroke="{INK}" stroke-width="7"/><path d="M52,960 C48,880 58,810 92,766" stroke="{SUITL}" stroke-width="11" fill="none" stroke-linecap="round"/>'
    o+=f'<path d="M78,760 C66,680 78,590 100,520 L190,520 C214,600 222,690 216,776Z" fill="{SKIN}" stroke="{INK}" stroke-width="7"/><path d="M168,524 C194,600 204,690 200,772 L212,774 C218,690 210,600 188,524Z" fill="{SHADE}"/><path d="M98,720 C92,660 98,600 112,548" stroke="{LIGHT}" stroke-width="10" fill="none" stroke-linecap="round"/>'
    o+=f'<path d="M64,742 C110,714 180,716 228,752 L222,806 C176,774 106,772 62,798Z" fill="{SUITL}" stroke="{INK}" stroke-width="7" stroke-linejoin="round"/>'
    # the cable: from the fist, round and away
    c='M150,540 C168,660 320,560 300,700 C286,800 150,770 176,900 C186,950 210,980 214,1010'
    # plug above the fist
    o+=f'<g transform="translate(146,0)"><path d="M-7,196 L0,176 L7,196 V214 H-7Z M-9,220 H9 V262 H-9Z M-9,268 H9 V300 H-9Z" fill="{BRL}" stroke="{INK}" stroke-width="5" stroke-linejoin="round"/><rect x="-24" y="300" width="48" height="26" rx="5" fill="{BR}" stroke="{INK}" stroke-width="6"/><rect x="-20" y="326" width="40" height="80" rx="4" fill="{RED}" stroke="{INK}" stroke-width="6"/><path d="M-11,334 V400" stroke="#e8705a" stroke-width="6"/></g>'
    # fist
    o+=f'<path d="M88,418 C84,396 108,388 124,394 L186,392 C212,396 216,420 210,450 C214,490 204,528 190,540 L104,540 C84,520 78,470 88,418Z" fill="{SKIN}" stroke="{INK}" stroke-width="7" stroke-linejoin="round"/>'
    o+=f'<path d="M196,404 C210,420 206,500 188,534 L170,534 C190,500 194,450 184,404Z" fill="{SHADE}"/>'
    for y in (424,458,492): o+=f'<path d="M92,{y} C120,{y-8} 150,{y-6} 172,{y+2}" stroke="{INK}" stroke-width="5" fill="none" stroke-linecap="round"/>'
    for y in (408,442,476,510): o+=f'<path d="M100,{y} C112,{y-5} 126,{y-5} 138,{y-3}" stroke="{LIGHT}" stroke-width="7" fill="none" stroke-linecap="round"/>'
    o+=f'<path d="M206,440 C190,430 150,440 140,462 C136,480 152,488 166,482 C184,478 200,476 208,470Z" fill="{SKIN}" stroke="{INK}" stroke-width="6" stroke-linejoin="round"/><path d="M144,466 C142,458 152,452 160,452 C160,462 154,470 146,474Z" fill="{RED}"/>'
    # sparks
    for a in range(-70,71,28):
        t=math.radians(a-90); o+=f'<path d="M{146+34*math.cos(t):.0f},{176+34*math.sin(t):.0f} L{146+(74 if a%56 else 96)*math.cos(t):.0f},{176+(74 if a%56 else 96)*math.sin(t):.0f}" stroke="{BRL}" stroke-width="9" stroke-linecap="round"/>'
    return o
def svg(inner,box,w,h): return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{box}" width="{w}" height="{h}">{inner}</svg>'
poster=ray(430,430,22,1300,'#c98a34','#e0ab55')+f'<circle cx="430" cy="440" r="318" fill="#7d1d16"/><circle cx="430" cy="440" r="300" fill="#a92c1c"/>'
fig=f'<g transform="translate(40,0)">{body()}<g transform="translate(0,46)">{head()}</g></g>{arm()}'
open('poster.svg','w').write(svg(poster+fig,'0 0 800 1000',800,1000))
icon=f'<defs><clipPath id="c"><circle cx="256" cy="256" r="226"/></clipPath></defs><circle cx="256" cy="256" r="252" fill="{INK}"/><circle cx="256" cy="256" r="246" fill="{BRD}"/><circle cx="256" cy="253" r="241" fill="{BR}"/><path d="M40,190 A226,226 0 0 1 380,62" stroke="{BRL}" stroke-width="7" fill="none" stroke-linecap="round"/><circle cx="256" cy="256" r="230" fill="{INK}"/><g clip-path="url(#c)"><g transform="translate(-24,-18) scale(.7)">{ray(400,390,16,900,"#a92c1c","#c4442c")}</g><g transform="translate(-112,-88) scale(.92)">{body()}<g transform="translate(0,46)">{head()}</g></g></g>'
open('icon.svg','w').write(svg(icon,'0 0 512 512',512,512))
for f,w in (('poster',800),('icon',512)): subprocess.run(['inkscape',f+'.svg','-o',f+'.png','-w',str(w)],capture_output=True)

from PIL import Image,ImageDraw,ImageFont
F=str(ROOT/'assets/fonts')+'/'
im=Image.open('poster.png').convert('RGB'); d=ImageDraw.Draw(im)
d.rectangle((0,846,800,1000),fill=INK); d.rectangle((0,852,800,858),fill=BR)
def line(t,y,size,c,font='Limelight-Regular.ttf'):
    f=ImageFont.truetype(F+font,size)
    while d.textlength(t,font=f)>730: size-=1; f=ImageFont.truetype(F+font,size)
    d.text((400,y),t,font=f,fill=c,anchor='mm')
line('SUE SAYS NO TO SILENCE!',910,70,BRL); line('MADE BY COMPUTERS',962,29,CREAM,'BarlowSemiCondensed-SemiBold.ttf')
d.rectangle((0,0,799,999),outline=INK,width=10); d.rectangle((14,14,785,985),outline=BRD,width=3)
im.save(ROOT/'assets/sue/sue.png')
Image.open('icon.png').resize((256,256),Image.LANCZOS).save(ROOT/'packaging/sue-no-decks.png')
(ROOT/'assets/sue/icon.svg').write_text(open('icon.svg').read())
