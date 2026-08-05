/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 40_trialdesign.sas
  Purpose  : Build the trial design domains TA, TE, TI, TS and TV from the protocol.
  Inputs   : REF.PROTOCOL_DESIGN
  Output   : SDTM.TA, SDTM.TE, SDTM.TI, SDTM.TS, SDTM.TV
  Author   : Statistical Programming
  Created  : 2023-07-11
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Written from the protocol rather than from collected data, which is why
  this is the one SDTM program with no RAW input. It changes only when the
  protocol is amended.
  ----------------------------------------------------------------------------*/

data sdtm.ta;
   length STUDYID $8 DOMAIN $2 ARMCD $8 ARM $40 TAETORD 8 ETCD $8 ELEMENT $40 EPOCH $20;
   STUDYID = "&studyid"; DOMAIN = "TA";
   ARMCD = "PBO"; ARM = "Placebo";
      ETCD = "SCRN"; ELEMENT = "Screening";    EPOCH = "SCREENING"; TAETORD = 1; output;
      ETCD = "PBO";  ELEMENT = "Placebo";      EPOCH = "TREATMENT"; TAETORD = 2; output;
      ETCD = "FUP";  ELEMENT = "Follow-up";    EPOCH = "FOLLOW-UP"; TAETORD = 3; output;
   ARMCD = "X10"; ARM = "XYZ 10 mg";
      ETCD = "SCRN"; ELEMENT = "Screening";    EPOCH = "SCREENING"; TAETORD = 1; output;
      ETCD = "X10";  ELEMENT = "XYZ 10 mg";    EPOCH = "TREATMENT"; TAETORD = 2; output;
      ETCD = "FUP";  ELEMENT = "Follow-up";    EPOCH = "FOLLOW-UP"; TAETORD = 3; output;
   ARMCD = "X20"; ARM = "XYZ 20 mg";
      ETCD = "SCRN"; ELEMENT = "Screening";    EPOCH = "SCREENING"; TAETORD = 1; output;
      ETCD = "X20";  ELEMENT = "XYZ 20 mg";    EPOCH = "TREATMENT"; TAETORD = 2; output;
      ETCD = "FUP";  ELEMENT = "Follow-up";    EPOCH = "FOLLOW-UP"; TAETORD = 3; output;
run;

data sdtm.te;
   length STUDYID $8 DOMAIN $2 ETCD $8 ELEMENT $40 TESTRL $200 TEENRL $200 TEDUR $20;
   STUDYID = "&studyid"; DOMAIN = "TE";
   ETCD = "SCRN"; ELEMENT = "Screening";
      TESTRL = "Informed consent"; TEENRL = "Randomisation"; TEDUR = "P28D"; output;
   ETCD = "PBO"; ELEMENT = "Placebo";
      TESTRL = "First dose"; TEENRL = "Last dose"; TEDUR = "P364D"; output;
   ETCD = "X10"; ELEMENT = "XYZ 10 mg";
      TESTRL = "First dose"; TEENRL = "Last dose"; TEDUR = "P364D"; output;
   ETCD = "X20"; ELEMENT = "XYZ 20 mg";
      TESTRL = "First dose"; TEENRL = "Last dose"; TEDUR = "P364D"; output;
   ETCD = "FUP"; ELEMENT = "Follow-up";
      TESTRL = "Last dose"; TEENRL = "Final visit"; TEDUR = "P28D"; output;
run;

data sdtm.tv;
   length STUDYID $8 DOMAIN $2 VISIT $40 ARMCD $8 TVSTRL $200;
   STUDYID = "&studyid"; DOMAIN = "TV"; ARMCD = "";
   VISITNUM = 0;  VISIT = "Screening";        TVSTRL = "Day -28 to -1"; output;
   VISITNUM = 1;  VISIT = "Baseline";         TVSTRL = "Day 1";         output;
   VISITNUM = 2;  VISIT = "Week 2";           TVSTRL = "Day 14";        output;
   VISITNUM = 4;  VISIT = "Week 4";           TVSTRL = "Day 28";        output;
   VISITNUM = 8;  VISIT = "Week 8";           TVSTRL = "Day 56";        output;
   VISITNUM = 12; VISIT = "Week 12";          TVSTRL = "Day 84";        output;
   VISITNUM = 24; VISIT = "Week 24";          TVSTRL = "Day 168";       output;
   VISITNUM = 36; VISIT = "Week 36";          TVSTRL = "Day 252";       output;
   VISITNUM = 52; VISIT = "Week 52";          TVSTRL = "Day 364";       output;
   VISITNUM = 99; VISIT = "End of Treatment"; TVSTRL = "Early withdrawal"; output;
run;

data sdtm.ti;
   length STUDYID $8 DOMAIN $2 IETESTCD $8 IETEST $200 IECAT $20;
   STUDYID = "&studyid"; DOMAIN = "TI";
   IECAT = "INCLUSION";
   IETESTCD = "INCL01"; IETEST = "Aged 18 years or older at screening"; output;
   IETESTCD = "INCL02"; IETEST = "Documented diagnosis for at least 6 months"; output;
   IETESTCD = "INCL03"; IETEST = "Symptom severity score of 12 or greater"; output;
   IECAT = "EXCLUSION";
   IETESTCD = "EXCL01"; IETEST = "Participation in another trial within 30 days"; output;
   IETESTCD = "EXCL02"; IETEST = "Clinically significant hepatic impairment"; output;
   IETESTCD = "EXCL03"; IETEST = "Pregnancy or breastfeeding"; output;
run;

data sdtm.ts;
   length STUDYID $8 DOMAIN $2 TSPARMCD $8 TSPARM $40 TSVAL $200;
   STUDYID = "&studyid"; DOMAIN = "TS"; TSSEQ = 1;
   TSPARMCD = "TITLE";    TSPARM = "Trial Title";
      TSVAL = "A 52-Week Randomised Double-Blind Placebo-Controlled Trial of XYZ"; output;
   TSPARMCD = "PHASE";    TSPARM = "Trial Phase Classification"; TSVAL = "PHASE III TRIAL"; output;
   TSPARMCD = "TTYPE";    TSPARM = "Trial Type";                 TSVAL = "EFFICACY"; output;
   TSPARMCD = "RANDOM";   TSPARM = "Trial is Randomised";        TSVAL = "Y"; output;
   TSPARMCD = "TBLIND";   TSPARM = "Trial Blinding Schema";      TSVAL = "DOUBLE BLIND"; output;
   TSPARMCD = "TCNTRL";   TSPARM = "Control Type";               TSVAL = "PLACEBO"; output;
   TSPARMCD = "PLANSUB";  TSPARM = "Planned Number of Subjects"; TSVAL = "400"; output;
   TSPARMCD = "AGEMIN";   TSPARM = "Planned Minimum Age";        TSVAL = "P18Y"; output;
run;
