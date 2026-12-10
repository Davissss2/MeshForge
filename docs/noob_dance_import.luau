-- MeshForge Roblox Animation Importer (Auto R6/R15 Motor6D C0 Retargeting + KeyframeSequence)
-- Clip: dance | Duration: 1.60s | Frames: 49 | Target: Noob
local CLIP_NAME = "dance"
local TARGET_NPC = "Noob"
local LOOPED = true
local AUTO_PLAY = true
local DURATION = 1.6000

local FRAMES = {
  {0.0000, {["Torso"]={-0.0000,0.0740,-0.0000,0.00456,-0.10443,0.04338,0.99358}, ["Head"]={0.06095,0.09945,-0.09201,0.98890}, ["Left Arm"]={0.88809,0.25466,0.10548,0.36786}, ["Right Arm"]={0.27224,-0.04312,-0.15037,0.94943}, ["Left Leg"]={0.22440,-0.01569,-0.06797,0.97200}, ["Right Leg"]={-0.03489,-0.00091,0.02616,0.99905}}},
  {0.0333, {["Torso"]={-0.0242,0.0900,-0.0000,0.00128,-0.10138,0.04188,0.99397}, ["Head"]={0.05260,0.09556,-0.08881,0.99006}, ["Left Arm"]={0.86821,0.24938,0.11235,0.41399}, ["Right Arm"]={0.28291,-0.05020,-0.15219,0.94566}, ["Left Leg"]={0.21171,-0.01464,-0.06453,0.97509}, ["Right Leg"]={-0.02770,-0.00044,0.02671,0.99926}}},
  {0.0667, {["Torso"]={-0.0529,0.1082,-0.0000,-0.00192,-0.09074,0.03703,0.99518}, ["Head"]={0.04217,0.08443,-0.07972,0.99234}, ["Left Arm"]={0.83784,0.23912,0.12027,0.47579}, ["Right Arm"]={0.32077,-0.06545,-0.15386,0.93228}, ["Left Leg"]={0.19257,-0.01323,-0.06050,0.97933}, ["Right Leg"]={-0.01153,0.00078,0.02954,0.99950}}},
  {0.1000, {["Torso"]={-0.0826,0.1224,-0.0000,-0.00499,-0.07395,0.02947,0.99681}, ["Head"]={0.03013,0.06739,-0.06581,0.99510}, ["Left Arm"]={0.79482,0.22351,0.12859,0.54934}, ["Right Arm"]={0.38186,-0.08787,-0.15488,0.90690}, ["Left Leg"]={0.16834,-0.01154,-0.05602,0.98407}, ["Right Leg"]={0.01189,0.00262,0.03423,0.99934}}},
  {0.1333, {["Torso"]={-0.1097,0.1270,-0.0000,-0.00791,-0.05244,0.01984,0.99840}, ["Head"]={0.01699,0.04583,-0.04820,0.99764}, ["Left Arm"]={0.73794,0.20258,0.13653,0.62910}, ["Right Arm"]={0.46129,-0.11616,-0.15448,0.86594}, ["Left Leg"]={0.14039,-0.00966,-0.05126,0.98872}, ["Right Leg"]={0.04078,0.00492,0.04031,0.99834}}},
  {0.1667, {["Torso"]={-0.1310,0.1189,-0.0000,-0.01063,-0.02770,0.00882,0.99952}, ["Head"]={0.00329,0.02117,-0.02806,0.99938}, ["Left Arm"]={0.66822,0.17711,0.14323,0.70823}, ["Right Arm"]={0.55173,-0.14810,-0.15183,0.80660}, ["Left Leg"]={0.11020,-0.00769,-0.04640,0.99280}, ["Right Leg"]={0.07326,0.00752,0.04733,0.99616}}},
  {0.2000, {["Torso"]={-0.1428,0.1206,-0.0000,-0.01310,-0.00127,-0.00291,0.99991}, ["Head"]={-0.01040,-0.00506,-0.00662,0.99991}, ["Left Arm"]={0.58961,0.14883,0.14808,0.77992}, ["Right Arm"]={0.64327,-0.18058,-0.14643,0.72949}, ["Left Leg"]={0.07930,-0.00570,-0.04162,0.99597}, ["Right Leg"]={0.10739,0.01026,0.05481,0.99265}}},
  {0.2333, {["Torso"]={-0.1449,0.1345,-0.0000,-0.01528,0.02528,-0.01465,0.99946}, ["Head"]={-0.02346,-0.03129,0.01483,0.99913}, ["Left Arm"]={0.50843,0.12017,0.15086,0.83922}, ["Right Arm"]={0.72566,-0.21018,-0.13853,0.64035}, ["Left Leg"]={0.04926,-0.00382,-0.03714,0.99809}, ["Right Leg"]={0.14119,0.01299,0.06229,0.98794}}},
  {0.2667, {["Torso"]={-0.1402,0.1363,-0.0000,-0.01712,0.05035,-0.02568,0.99825}, ["Head"]={-0.03531,-0.05595,0.03501,0.99719}, ["Left Arm"]={0.43178,0.09365,0.15187,0.88416}, ["Right Arm"]={0.79179,-0.23438,-0.12919,0.54904}, ["Left Leg"]={0.02166,-0.00212,-0.03315,0.99921}, ["Right Leg"]={0.17273,0.01555,0.06930,0.98240}}},
  {0.3000, {["Torso"]={-0.1294,0.1562,-0.0000,-0.01860,0.07241,-0.03532,0.99658}, ["Head"]={-0.04540,-0.07755,0.05269,0.99456}, ["Left Arm"]={0.36584,0.07137,0.15168,0.91546}, ["Right Arm"]={0.83942,-0.25223,-0.11988,0.46625}, ["Left Leg"]={-0.00200,-0.00071,-0.02987,0.99955}, ["Right Leg"]={0.20017,0.01777,0.07542,0.97669}}},
  {0.3333, {["Torso"]={-0.1137,0.1851,-0.0000,-0.01968,0.08995,-0.04290,0.99483}, ["Head"]={-0.05320,-0.09464,0.06668,0.99185}, ["Left Arm"]={0.31518,0.05483,0.15099,0.93534}, ["Right Arm"]={0.87021,-0.26406,-0.11202,0.40058}, ["Left Leg"]={-0.02025,0.00032,-0.02748,0.99942}, ["Right Leg"]={0.22177,0.01952,0.08025,0.97159}}},
  {0.3667, {["Torso"]={-0.0940,0.2061,-0.0000,-0.02033,0.10153,-0.04777,0.99348}, ["Head"]={-0.05824,-0.10588,0.07589,0.98977}, ["Left Arm"]={0.28306,0.04508,0.15041,0.94616}, ["Right Arm"]={0.88724,-0.27075,-0.10671,0.35792}, ["Left Leg"]={-0.03168,0.00089,-0.02618,0.99915}, ["Right Leg"]={0.23592,0.02067,0.08343,0.96796}}},
  {0.4000, {["Torso"]={-0.0714,0.2142,-0.0000,-0.02053,0.10571,-0.04930,0.99296}, ["Head"]={-0.06002,-0.10992,0.07920,0.98896}, ["Left Arm"]={0.27224,0.04312,0.15037,0.94943}, ["Right Arm"]={0.89279,-0.27295,-0.10478,0.34271}, ["Left Leg"]={-0.03489,0.00091,-0.02616,0.99905}, ["Right Leg"]={0.24100,0.02108,0.08457,0.96660}}},
  {0.4333, {["Torso"]={-0.0407,0.2036,-0.0000,-0.02025,0.10154,-0.04700,0.99351}, ["Head"]={-0.05824,-0.10588,0.07589,0.98977}, ["Left Arm"]={0.28494,0.05011,0.15117,0.94522}, ["Right Arm"]={0.88724,-0.27075,-0.10671,0.35792}, ["Left Leg"]={-0.02871,0.00028,-0.02766,0.99921}, ["Right Leg"]={0.23592,0.02067,0.08343,0.96796}}},
  {0.4667, {["Torso"]={-0.0000,0.1772,-0.0000,-0.01951,0.08997,-0.04126,0.99490}, ["Head"]={-0.05320,-0.09464,0.06668,0.99185}, ["Left Arm"]={0.31947,0.06575,0.15260,0.93292}, ["Right Arm"]={0.87021,-0.26406,-0.11202,0.40058}, ["Left Leg"]={-0.01392,-0.00098,-0.03062,0.99943}, ["Right Leg"]={0.22177,0.01952,0.08025,0.97159}}},
  {0.5000, {["Torso"]={0.0446,0.1428,-0.0000,-0.01833,0.07243,-0.03274,0.99667}, ["Head"]={-0.04540,-0.07755,0.05269,0.99456}, ["Left Arm"]={0.37322,0.08911,0.15414,0.91050}, ["Right Arm"]={0.83942,-0.25223,-0.11988,0.46625}, ["Left Leg"]={0.00799,-0.00276,-0.03479,0.99936}, ["Right Leg"]={0.20017,0.01777,0.07542,0.97669}}},
  {0.5333, {["Torso"]={0.0873,0.1347,-0.0000,-0.01675,0.05038,-0.02214,0.99834}, ["Head"]={-0.03531,-0.05595,0.03501,0.99719}, ["Left Arm"]={0.44288,0.11899,0.15508,0.87501}, ["Right Arm"]={0.79179,-0.23438,-0.12919,0.54904}, ["Left Leg"]={0.03548,-0.00495,-0.03993,0.99856}, ["Right Leg"]={0.17273,0.01555,0.06930,0.98240}}},
  {0.5667, {["Torso"]={0.1220,0.1320,-0.0000,-0.01481,0.02531,-0.01013,0.99952}, ["Head"]={-0.02346,-0.03129,0.01483,0.99913}, ["Left Arm"]={0.52338,0.15346,0.15458,0.82379}, ["Right Arm"]={0.72566,-0.21018,-0.13853,0.64035}, ["Left Leg"]={0.06696,-0.00743,-0.04577,0.99668}, ["Right Leg"]={0.14119,0.01299,0.06229,0.98794}}},
  {0.6000, {["Torso"]={0.1428,0.1172,-0.0000,-0.01253,-0.00124,0.00254,0.99992}, ["Head"]={-0.01040,-0.00506,-0.00662,0.99991}, ["Left Arm"]={0.60765,0.18970,0.15192,0.75611}, ["Right Arm"]={0.64327,-0.18058,-0.14643,0.72949}, ["Left Leg"]={0.10074,-0.01007,-0.05204,0.99350}, ["Right Leg"]={0.10739,0.01026,0.05481,0.99265}}},
  {0.6333, {["Torso"]={0.1491,0.1323,-0.0000,-0.00996,-0.02767,0.01515,0.99945}, ["Head"]={0.00329,0.02117,-0.02806,0.99938}, ["Left Arm"]={0.68763,0.22432,0.14678,0.67476}, ["Right Arm"]={0.55173,-0.14810,-0.15183,0.80660}, ["Left Leg"]={0.13510,-0.01275,-0.05846,0.98902}, ["Right Leg"]={0.07326,0.00752,0.04733,0.99616}}},
  {0.6667, {["Torso"]={0.1454,0.1311,-0.0000,-0.00716,-0.05241,0.02694,0.99824}, ["Head"]={0.01699,0.04583,-0.04820,0.99764}, ["Left Arm"]={0.75653,0.25427,0.13944,0.58614}, ["Right Arm"]={0.46129,-0.11616,-0.15448,0.86594}, ["Left Leg"]={0.16831,-0.01534,-0.06476,0.98348}, ["Right Leg"]={0.04078,0.00492,0.04031,0.99834}}},
  {0.7000, {["Torso"]={0.1339,0.1428,-0.0000,-0.00418,-0.07392,0.03721,0.99656}, ["Head"]={0.03013,0.06739,-0.06581,0.99510}, ["Left Arm"]={0.81074,0.27767,0.13074,0.49850}, ["Right Arm"]={0.38186,-0.08787,-0.15488,0.90690}, ["Left Leg"]={0.19870,-0.01773,-0.07070,0.97735}, ["Right Leg"]={0.01189,0.00262,0.03423,0.99934}}},
  {0.7333, {["Torso"]={0.1164,0.1772,-0.0000,-0.00105,-0.09070,0.04527,0.99485}, ["Head"]={0.04217,0.08443,-0.07972,0.99234}, ["Left Arm"]={0.85015,0.29403,0.12170,0.41950}, ["Right Arm"]={0.32077,-0.06545,-0.15386,0.93228}, ["Left Leg"]={0.22471,-0.01979,-0.07605,0.97125}, ["Right Leg"]={-0.01153,0.00078,0.02954,0.99950}}},
  {0.7667, {["Torso"]={0.0949,0.2036,-0.0000,0.00218,-0.10134,0.05043,0.99357}, ["Head"]={0.05260,0.09556,-0.08881,0.99006}, ["Left Arm"]={0.87694,0.30382,0.11323,0.35475}, ["Right Arm"]={0.28291,-0.05020,-0.15219,0.94566}, ["Left Leg"]={0.24488,-0.02144,-0.08060,0.96596}, ["Right Leg"]={-0.02770,-0.00044,0.02671,0.99926}}},
  {0.8000, {["Torso"]={0.0714,0.2142,-0.0000,0.00547,-0.10439,0.05205,0.99316}, ["Head"]={0.06095,0.09945,-0.09201,0.98890}, ["Left Arm"]={0.89401,0.30783,0.10599,0.30783}, ["Right Arm"]={0.27224,-0.04312,-0.15037,0.94943}, ["Left Leg"]={0.25783,-0.02256,-0.08419,0.96225}, ["Right Leg"]={-0.03489,-0.00091,0.02616,0.99905}}},
  {0.8333, {["Torso"]={0.0398,0.1970,-0.0000,0.00932,-0.09869,0.04960,0.99384}, ["Head"]={0.06801,0.09518,-0.08856,0.98918}, ["Left Arm"]={0.90585,0.30700,0.09933,0.27444}, ["Right Arm"]={0.29268,-0.04457,-0.14822,0.94360}, ["Left Leg"]={0.26408,-0.02322,-0.08715,0.96028}, ["Right Leg"]={-0.03227,-0.00054,0.02830,0.99908}}},
  {0.8667, {["Torso"]={-0.0026,0.1560,-0.0000,0.01409,-0.08507,0.04349,0.99533}, ["Head"]={0.07485,0.08364,-0.07920,0.99052}, ["Left Arm"]={0.91574,0.30247,0.09236,0.24778}, ["Right Arm"]={0.34289,-0.05352,-0.14509,0.92656}, ["Left Leg"]={0.26556,-0.02360,-0.08995,0.95960}, ["Right Leg"]={-0.02124,0.00057,0.03291,0.99923}}},
  {0.9000, {["Torso"]={-0.0491,0.1071,-0.0000,0.01956,-0.06502,0.03439,0.99710}, ["Head"]={0.08139,0.06620,-0.06502,0.99235}, ["Left Arm"]={0.92424,0.29505,0.08522,0.22683}, ["Right Arm"]={0.41960,-0.06923,-0.14024,0.89413}, ["Left Leg"]={0.26307,-0.02371,-0.09257,0.96003}, ["Right Leg"]={-0.00340,0.00227,0.03949,0.99921}}},
  {0.9333, {["Torso"]={-0.0926,0.0726,-0.0000,0.02547,-0.04009,0.02302,0.99861}, ["Head"]={0.08751,0.04423,-0.04716,0.99406}, ["Left Arm"]={0.93168,0.28543,0.07805,0.21075}, ["Right Arm"]={0.51740,-0.09057,-0.13271,0.84052}, ["Left Leg"]={0.25740,-0.02362,-0.09498,0.96134}, ["Right Leg"]={0.01965,0.00443,0.04755,0.99867}}},
  {0.9667, {["Torso"]={-0.1261,0.1051,-0.0000,0.03158,-0.01188,0.01011,0.99938}, ["Head"]={0.09312,0.01918,-0.02678,0.99511}, ["Left Arm"]={0.93821,0.27422,0.07097,0.19882}, ["Right Arm"]={0.62622,-0.11546,-0.12169,0.76138}, ["Left Leg"]={0.24929,-0.02335,-0.09714,0.96326}, ["Right Leg"]={0.04627,0.00689,0.05654,0.99730}}},
  {1.0000, {["Torso"]={-0.1428,0.1264,-0.0000,0.03763,0.01792,-0.00359,0.99912}, ["Head"]={0.09810,-0.00741,-0.00512,0.99514}, ["Left Arm"]={0.94392,0.26198,0.06414,0.19045}, ["Right Arm"]={0.73163,-0.14069,-0.10726,0.65835}, ["Left Leg"]={0.23952,-0.02294,-0.09902,0.96556}, ["Right Leg"]={0.07474,0.00951,0.06596,0.99497}}},
  {1.0333, {["Torso"]={-0.1392,0.1573,-0.0000,0.04335,0.04758,-0.01727,0.99778}, ["Head"]={0.10236,-0.03398,0.01654,0.99403}, ["Left Arm"]={0.94881,0.24932,0.05773,0.18511}, ["Right Arm"]={0.81971,-0.16288,-0.09073,0.54158}, ["Left Leg"]={0.22884,-0.02244,-0.10058,0.96799}, ["Right Leg"]={0.10333,0.01212,0.07525,0.99172}}},
  {1.0667, {["Torso"]={-0.1203,0.2988,-0.0000,0.04850,0.07540,-0.03016,0.99552}, ["Head"]={0.10584,-0.05897,0.03691,0.99195}, ["Left Arm"]={0.95287,0.23689,0.05193,0.18229}, ["Right Arm"]={0.88332,-0.17998,-0.07429,0.42641}, ["Left Leg"]={0.21805,-0.02189,-0.10179,0.97037}, ["Right Leg"]={0.13032,0.01457,0.08391,0.98781}}},
  {1.1000, {["Torso"]={-0.0915,0.4641,-0.0000,0.05285,0.09970,-0.04149,0.99275}, ["Head"]={0.10854,-0.08085,0.05476,0.98928}, ["Left Arm"]={0.95606,0.22538,0.04697,0.18152}, ["Right Arm"]={0.92355,-0.19171,-0.05994,0.32667}, ["Left Leg"]={0.20794,-0.02132,-0.10263,0.97251}, ["Right Leg"]={0.15403,0.01672,0.09142,0.98368}}},
  {1.1333, {["Torso"]={-0.0582,0.6214,-0.0000,0.05618,0.11892,-0.05054,0.99002}, ["Head"]={0.11044,-0.09817,0.06891,0.98662}, ["Left Arm"]={0.95835,0.21554,0.04310,0.18232}, ["Right Arm"]={0.94608,-0.19896,-0.04899,0.25090}, ["Left Leg"]={0.19932,-0.02077,-0.10306,0.97428}, ["Right Leg"]={0.17286,0.01842,0.09734,0.97995}}},
  {1.1667, {["Torso"]={-0.0259,0.7391,-0.0000,0.05830,0.13154,-0.05661,0.98797}, ["Head"]={0.11157,-0.10957,0.07821,0.98460}, ["Left Arm"]={0.95973,0.20817,0.04058,0.18420}, ["Right Arm"]={0.95695,-0.20285,-0.04209,0.20330}, ["Left Leg"]={0.19299,-0.02030,-0.10306,0.97556}, ["Right Leg"]={0.18528,0.01954,0.10122,0.97726}}},
  {1.2000, {["Torso"]={-0.0000,0.7854,-0.0000,0.05903,0.13608,-0.05903,0.98717}, ["Head"]={0.11195,-0.11367,0.08157,0.98382}, ["Left Arm"]={0.96018,0.20409,0.03967,0.18664}, ["Right Arm"]={0.96018,-0.20409,-0.03967,0.18664}, ["Left Leg"]={0.18976,-0.01994,-0.10261,0.97625}, ["Right Leg"]={0.18976,0.01994,0.10261,0.97625}}},
  {1.2333, {["Torso"]={0.0224,0.7416,-0.0000,0.05822,0.13153,-0.05739,0.98794}, ["Head"]={0.11157,-0.10957,0.07821,0.98460}, ["Left Arm"]={0.95967,0.20351,0.04055,0.18967}, ["Right Arm"]={0.95695,-0.20285,-0.04209,0.20330}, ["Left Leg"]={0.18997,-0.01969,-0.10159,0.97632}, ["Right Leg"]={0.18528,0.01954,0.10122,0.97726}}},
  {1.2667, {["Torso"]={0.0463,0.6294,-0.0000,0.05600,0.11889,-0.05218,0.98995}, ["Head"]={0.11044,-0.09817,0.06891,0.98662}, ["Left Arm"]={0.95825,0.20572,0.04305,0.19386}, ["Right Arm"]={0.94608,-0.19896,-0.04899,0.25090}, ["Left Leg"]={0.19293,-0.01947,-0.09996,0.97591}, ["Right Leg"]={0.17287,0.01842,0.09734,0.97995}}},
  {1.3000, {["Torso"]={0.0692,0.4775,-0.0000,0.05256,0.09967,-0.04407,0.99265}, ["Head"]={0.10854,-0.08085,0.05476,0.98928}, ["Left Arm"]={0.95596,0.21012,0.04690,0.19949}, ["Right Arm"]={0.92355,-0.19171,-0.05994,0.32667}, ["Left Leg"]={0.19797,-0.01927,-0.09779,0.97513}, ["Right Leg"]={0.15403,0.01672,0.09142,0.98368}}},
  {1.3333, {["Torso"]={0.0886,0.3147,-0.0000,0.04811,0.07536,-0.03371,0.99542}, ["Head"]={0.10584,-0.05897,0.03691,0.99195}, ["Left Arm"]={0.95280,0.21611,0.05185,0.20684}, ["Right Arm"]={0.88332,-0.17998,-0.07429,0.42641}, ["Left Leg"]={0.20439,-0.01909,-0.09516,0.97407}, ["Right Leg"]={0.13032,0.01457,0.08391,0.98781}}},
  {1.3667, {["Torso"]={0.1021,0.1697,-0.0000,0.04286,0.04755,-0.02180,0.99771}, ["Head"]={0.10236,-0.03398,0.01654,0.99403}, ["Left Arm"]={0.94877,0.22310,0.05765,0.21618}, ["Right Arm"]={0.81971,-0.16288,-0.09073,0.54158}, ["Left Leg"]={0.21151,-0.01889,-0.09217,0.97284}, ["Right Leg"]={0.10333,0.01212,0.07525,0.99172}}},
  {1.4000, {["Torso"]={0.1071,0.1303,-0.0000,0.03705,0.01788,-0.00906,0.99911}, ["Head"]={0.09810,-0.00741,-0.00512,0.99514}, ["Left Arm"]={0.94386,0.23052,0.06407,0.22780}, ["Right Arm"]={0.73163,-0.14069,-0.10726,0.65835}, ["Left Leg"]={0.21864,-0.01866,-0.08889,0.97157}, ["Right Leg"]={0.07474,0.00951,0.06596,0.99497}}},
  {1.4333, {["Torso"]={0.1021,0.1099,-0.0000,0.03091,-0.01191,0.00376,0.99944}, ["Head"]={0.09312,0.01918,-0.02678,0.99511}, ["Left Arm"]={0.93799,0.23784,0.07091,0.24203}, ["Right Arm"]={0.62622,-0.11546,-0.12169,0.76138}, ["Left Leg"]={0.22513,-0.01838,-0.08541,0.97040}, ["Right Leg"]={0.04627,0.00689,0.05654,0.99730}}},
  {1.4667, {["Torso"]={0.0886,0.0781,-0.0000,0.02472,-0.04012,0.01590,0.99876}, ["Head"]={0.08751,0.04423,-0.04716,0.99406}, ["Left Arm"]={0.93108,0.24456,0.07799,0.25924}, ["Right Arm"]={0.51740,-0.09057,-0.13271,0.84052}, ["Left Leg"]={0.23029,-0.01804,-0.08182,0.96951}, ["Right Leg"]={0.01965,0.00443,0.04755,0.99867}}},
  {1.5000, {["Torso"]={0.0692,0.0472,-0.0000,0.01874,-0.06505,0.02663,0.99735}, ["Head"]={0.08139,0.06620,-0.06502,0.99235}, ["Left Arm"]={0.92296,0.25015,0.08513,0.27985}, ["Right Arm"]={0.41960,-0.06923,-0.14024,0.89413}, ["Left Leg"]={0.23347,-0.01762,-0.07820,0.96906}, ["Right Leg"]={-0.00340,0.00227,0.03949,0.99921}}},
  {1.5333, {["Torso"]={0.0463,0.0543,-0.0000,0.01323,-0.08510,0.03523,0.99566}, ["Head"]={0.07485,0.08364,-0.07920,0.99052}, ["Left Arm"]={0.91339,0.25411,0.09220,0.30439}, ["Right Arm"]={0.34289,-0.05352,-0.14509,0.92656}, ["Left Leg"]={0.23400,-0.01710,-0.07463,0.96922}, ["Right Leg"]={-0.02124,0.00057,0.03291,0.99923}}},
  {1.5667, {["Torso"]={0.0224,0.0627,-0.0000,0.00842,-0.09873,0.04104,0.99423}, ["Head"]={0.06801,0.09518,-0.08856,0.98918}, ["Left Arm"]={0.90196,0.25583,0.09903,0.33348}, ["Right Arm"]={0.29268,-0.04457,-0.14822,0.94360}, ["Left Leg"]={0.23121,-0.01646,-0.07119,0.97016}, ["Right Leg"]={-0.03227,-0.00054,0.02830,0.99908}}},
  {1.6000, {["Torso"]={-0.0000,0.0740,-0.0000,0.00456,-0.10443,0.04338,0.99358}, ["Head"]={0.06095,0.09945,-0.09201,0.98890}, ["Left Arm"]={0.88809,0.25466,0.10548,0.36786}, ["Right Arm"]={0.27224,-0.04312,-0.15037,0.94943}, ["Left Leg"]={0.22440,-0.01569,-0.06797,0.97200}, ["Right Leg"]={-0.03489,-0.00091,0.02616,0.99905}}},
}

local EVENTS = {
  {0.2000, "beat", "1"},
  {0.6000, "beat", "2"},
  {1.0000, "beat", "3"},
  {1.2000, "beat", "jump"},
}

-- Auto-locate target NPC (named -> Selection -> first Humanoid Model in Workspace)
local Selection = game:GetService("Selection")
local function findTargetNpc()
    if TARGET_NPC ~= "" then
        local exact = workspace:FindFirstChild(TARGET_NPC, true)
        if exact and exact:IsA("Model") and exact:FindFirstChildOfClass("Humanoid") then
            return exact
        end
    end
    for _, sel in ipairs(Selection:Get()) do
        if sel:IsA("Model") and sel:FindFirstChildOfClass("Humanoid") then
            return sel
        end
    end
    for _, obj in ipairs(workspace:GetDescendants()) do
        if obj:IsA("Humanoid") and obj.Parent and obj.Parent:IsA("Model") then
            return obj.Parent
        end
    end
    return nil
end

local npc = findTargetNpc()
assert(npc, "[MeshForge] No Humanoid NPC found in Workspace. Insert an R6 or R15 rig first.")
local hum = npc:FindFirstChildOfClass("Humanoid")

-- Cross-archetype bone alias map so R6, R15, Humanoid & Mixamo clips work on ANY Roblox NPC
local ALIASES = {
    ["Torso"] = { "Torso", "LowerTorso", "UpperTorso", "hips", "mixamorig:Hips" },
    ["LowerTorso"] = { "LowerTorso", "Torso", "hips", "mixamorig:Hips" },
    ["UpperTorso"] = { "UpperTorso", "chest", "spine", "mixamorig:Spine2", "mixamorig:Spine" },
    ["Head"] = { "Head", "head", "mixamorig:Head" },
    ["Left Arm"] = { "Left Arm", "LeftUpperArm", "upper_arm_l", "mixamorig:LeftArm" },
    ["Right Arm"] = { "Right Arm", "RightUpperArm", "upper_arm_r", "mixamorig:RightArm" },
    ["Left Leg"] = { "Left Leg", "LeftUpperLeg", "thigh_l", "mixamorig:LeftUpLeg" },
    ["Right Leg"] = { "Right Leg", "RightUpperLeg", "thigh_r", "mixamorig:RightUpLeg" },
    ["LeftUpperArm"] = { "LeftUpperArm", "Left Arm", "upper_arm_l", "mixamorig:LeftArm" },
    ["LeftLowerArm"] = { "LeftLowerArm", "lower_arm_l", "mixamorig:LeftForeArm" },
    ["LeftHand"] = { "LeftHand", "hand_l", "mixamorig:LeftHand" },
    ["RightUpperArm"] = { "RightUpperArm", "Right Arm", "upper_arm_r", "mixamorig:RightArm" },
    ["RightLowerArm"] = { "RightLowerArm", "lower_arm_r", "mixamorig:RightForeArm" },
    ["RightHand"] = { "RightHand", "hand_r", "mixamorig:RightHand" },
    ["LeftUpperLeg"] = { "LeftUpperLeg", "Left Leg", "thigh_l", "mixamorig:LeftUpLeg" },
    ["LeftLowerLeg"] = { "LeftLowerLeg", "shin_l", "mixamorig:LeftLeg" },
    ["LeftFoot"] = { "LeftFoot", "foot_l", "mixamorig:LeftFoot" },
    ["RightUpperLeg"] = { "RightUpperLeg", "Right Leg", "thigh_r", "mixamorig:RightUpLeg" },
    ["RightLowerLeg"] = { "RightLowerLeg", "shin_r", "mixamorig:RightLeg" },
    ["RightFoot"] = { "RightFoot", "foot_r", "mixamorig:RightFoot" },
}

local function toCharCF(d)
    if #d == 7 then
        return CFrame.new(d[1], d[2], d[3], d[4], d[5], d[6], d[7])
    end
    return CFrame.new(0, 0, 0, d[1], d[2], d[3], d[4])
end

local function lookupDelta(partName, boneMap)
    if boneMap[partName] then return toCharCF(boneMap[partName]) end
    local list = ALIASES[partName]
    if list then
        for _, cand in ipairs(list) do
            if boneMap[cand] then return toCharCF(boneMap[cand]) end
        end
    end
    return nil
end

-- Introspect the NPC's exact Motor6D hierarchy & C0.Rotation
local childrenOf = {}
local motorOf = {}
local hasParent = {}
local allParts = {}
for _, d in ipairs(npc:GetDescendants()) do
    if d:IsA("Motor6D") and d.Part0 and d.Part1 then
        local p0, p1 = d.Part0.Name, d.Part1.Name
        motorOf[p1] = d
        hasParent[p1] = true
        allParts[p0] = true
        allParts[p1] = true
        childrenOf[p0] = childrenOf[p0] or {}
        table.insert(childrenOf[p0], p1)
    end
end
local rootName = "HumanoidRootPart"
if not allParts[rootName] then
    for pname in pairs(allParts) do
        if not hasParent[pname] then rootName = pname break end
    end
end

-- Build genuine Roblox KeyframeSequence inside npc.AnimSaves
local animSaves = npc:FindFirstChild("AnimSaves")
if not animSaves then
    animSaves = Instance.new("Model")
    animSaves.Name = "AnimSaves"
    animSaves.Parent = npc
end
local oldKfs = animSaves:FindFirstChild(CLIP_NAME)
if oldKfs then oldKfs:Destroy() end

local kfs = Instance.new("KeyframeSequence")
kfs.Name = CLIP_NAME
kfs.Loop = LOOPED
kfs.Priority = Enum.AnimationPriority.Action4
kfs:SetAttribute("MeshForgeDuration", DURATION)
kfs.Parent = animSaves

local function buildPoseNode(partName, boneMap, parentInst)
    local pose = Instance.new("Pose")
    pose.Name = partName
    local m = motorOf[partName]
    if m then
        local charCF = lookupDelta(partName, boneMap)
        if charCF then
            -- Exact Motor6D C0.Rotation compensation: T = R_C0^-1 * D_char * R_C0
            local rc0 = m.C0.Rotation
            pose.CFrame = rc0:Inverse() * charCF * rc0
            pose.Weight = 1
        else
            pose.CFrame = CFrame.identity
            pose.Weight = 0
        end
    else
        pose.CFrame = CFrame.identity
        pose.Weight = 0
    end
    pose.EasingStyle = Enum.PoseEasingStyle.Linear
    pose.EasingDirection = Enum.PoseEasingDirection.InOut
    pose.Parent = parentInst
    local kids = childrenOf[partName]
    if kids then
        for _, cname in ipairs(kids) do
            buildPoseNode(cname, boneMap, pose)
        end
    end
end

for _, fr in ipairs(FRAMES) do
    local t, boneMap = fr[1], fr[2]
    local kf = Instance.new("Keyframe")
    kf.Name = "Keyframe"
    kf.Time = t
    kf.Parent = kfs
    buildPoseNode(rootName, boneMap, kf)
    for _, ev in ipairs(EVENTS) do
        if math.abs(ev[1] - t) < 0.002 then
            local mk = Instance.new("KeyframeMarker")
            mk.Name = ev[2]
            mk.Value = ev[3]
            mk.Parent = kf
        end
    end
end

-- Install lightweight runtime player Script (uses KeyframeSequenceProvider in Studio + Motor6D fallback)
if AUTO_PLAY then
    npc:SetAttribute("MFAnimClip", CLIP_NAME)
    npc:SetAttribute("MFAnimSpeed", 1.0)
    npc:SetAttribute("MFAnimPlaying", true)
    local oldPl = npc:FindFirstChild("MeshForgeAnimPlayer")
    if oldPl then oldPl:Destroy() end
    local scr = Instance.new("Script")
    scr.Name = "MeshForgeAnimPlayer"
    scr.RunContext = Enum.RunContext.Client
    scr.Source = [[-- MeshForge Runtime Roblox Animation Player (Native Animator + Motor6D Fallback)
local RunService = game:GetService("RunService")
local KSP = game:GetService("KeyframeSequenceProvider")

local npc = script.Parent
local hum = npc:WaitForChild("Humanoid")
local animator = hum:FindFirstChildOfClass("Animator") or Instance.new("Animator", hum)
local animSaves = npc:WaitForChild("AnimSaves")

local currentTrack = nil
local fallbackConn = nil

local function stopAll()
    if currentTrack then pcall(function() currentTrack:Stop(0.1) end) currentTrack = nil end
    if fallbackConn then fallbackConn:Disconnect() fallbackConn = nil end
end

local function playViaMotor6D(kfs)
    local motors = {}
    for _, d in ipairs(npc:GetDescendants()) do
        if d:IsA("Motor6D") and d.Part1 then motors[d.Part1.Name] = d end
    end
    local frames = {}
    for _, ch in ipairs(kfs:GetChildren()) do
        if ch:IsA("Keyframe") then
            local poses = {}
            for _, p in ipairs(ch:GetDescendants()) do
                if p:IsA("Pose") and p.Weight > 0 then poses[p.Name] = p.CFrame end
            end
            table.insert(frames, { t = ch.Time, poses = poses })
        end
    end
    table.sort(frames, function(a, b) return a.t < b.t end)
    if #frames < 2 then return end
    local dur = math.max(frames[#frames].t, 0.1)
    local elapsed = 0
    fallbackConn = RunService.Stepped:Connect(function(_, dt)
        if npc:GetAttribute("MFAnimPlaying") == false then return end
        local spd = tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0
        elapsed += dt * spd
        if kfs.Loop then elapsed = elapsed % dur else elapsed = math.min(elapsed, dur) end
        local f0, f1 = frames[1], frames[#frames]
        for i = 1, #frames - 1 do
            if elapsed >= frames[i].t and elapsed <= frames[i + 1].t then
                f0, f1 = frames[i], frames[i + 1]
                break
            end
        end
        local span = math.max(f1.t - f0.t, 1e-4)
        local alpha = math.clamp((elapsed - f0.t) / span, 0, 1)
        for name, m in pairs(motors) do
            local c0 = f0.poses[name] or CFrame.identity
            local c1 = f1.poses[name] or CFrame.identity
            m.Transform = c0:Lerp(c1, alpha)
        end
    end)
end

local function playClip(name)
    stopAll()
    local kfs = animSaves:FindFirstChild(name)
    if not kfs or not kfs:IsA("KeyframeSequence") then return end
    local ok, hashId = pcall(function() return KSP:RegisterKeyframeSequence(kfs) end)
    if ok and type(hashId) == "string" and #hashId > 0 then
        local anim = Instance.new("Animation")
        anim.AnimationId = hashId
        local okLoad, tr = pcall(function() return animator:LoadAnimation(anim) end)
        if okLoad and tr then
            tr.Looped = kfs.Loop
            tr.Priority = kfs.Priority
            tr:Play(0.1)
            tr:AdjustSpeed(tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0)
            currentTrack = tr
            return
        end
    end
    playViaMotor6D(kfs)
end

npc:GetAttributeChangedSignal("MFAnimClip"):Connect(function()
    playClip(tostring(npc:GetAttribute("MFAnimClip") or ""))
end)
npc:GetAttributeChangedSignal("MFAnimSpeed"):Connect(function()
    if currentTrack then currentTrack:AdjustSpeed(tonumber(npc:GetAttribute("MFAnimSpeed")) or 1.0) end
end)

playClip(tostring(npc:GetAttribute("MFAnimClip") or ""))
]]
    scr.Parent = npc
end

print(string.format(
    "MESHFORGE ANIM IMPORT OK -> %s.AnimSaves.%s (RigType=%s, keyframes=%d, events=%d, duration=%.2fs)",
    npc:GetFullName(), CLIP_NAME, hum and tostring(hum.RigType) or "?", #FRAMES, #EVENTS, DURATION
))
