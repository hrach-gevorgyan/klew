/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : 18_vs.sas
  Purpose  : Build the SDTM VS domain from the vital signs CRF.
  Inputs   : RAW.VITALS, SDTM.DM
  Output   : SDTM.VS
  Author   : Statistical Programming
  Created  : 2023-05-22
  SDTM IG  : 3.4
  ----------------------------------------------------------------------------
  Blood pressure is recorded three times at each visit and the protocol
  analyses the mean of the second and third. The individual readings stay in
  VS; the mean is derived in ADVS, because SDTM records what was collected.
  ----------------------------------------------------------------------------*/

%assert_exists(data=raw.vitals, minobs=1);

proc transpose data = raw.vitals out = work.vs_long (rename = (_name_ = vstestcd col1 = vsorres));
   by subjid visitno vsdtc;
   var sysbp diabp pulse temp resp weight height;
run;

data work.vs_named;
   set work.vs_long;
   length VSTEST $40 VSORRESU $10;
   select (upcase(vstestcd));
      when ("SYSBP")  do; VSTEST = "Systolic Blood Pressure";  VSORRESU = "mmHg";  end;
      when ("DIABP")  do; VSTEST = "Diastolic Blood Pressure"; VSORRESU = "mmHg";  end;
      when ("PULSE")  do; VSTEST = "Pulse Rate";               VSORRESU = "beats/min"; end;
      when ("TEMP")   do; VSTEST = "Temperature";              VSORRESU = "C";     end;
      when ("RESP")   do; VSTEST = "Respiratory Rate";         VSORRESU = "breaths/min"; end;
      when ("WEIGHT") do; VSTEST = "Weight";                   VSORRESU = "kg";    end;
      when ("HEIGHT") do; VSTEST = "Height";                   VSORRESU = "cm";    end;
      otherwise       do; VSTEST = "";                         VSORRESU = "";      end;
   end;
   if not missing(vsorres);
run;

/* Sorted so the sequence number below follows collection order. */
proc sort;
   by subjid vsdtc vstestcd;
run;

data sdtm.vs;
   length STUDYID $8 DOMAIN $2 USUBJID $20 VSTESTCD $8 VSTEST $40
          VSPOS $20 VSORRES $20 VSORRESU $10 VSSTRESC $20 VSSTRESU $10
          VSBLFL $1 VSDTC $19 VISIT $40;

   merge work.vs_named (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID  = "&studyid";
   DOMAIN   = "VS";
   VSTESTCD = upcase(vstestcd);
   VSPOS    = "SITTING";
   VSORRES  = strip(put(vsorres, best12.));
   VSSTRESN = vsorres;
   VSSTRESC = VSORRES;
   VSSTRESU = VSORRESU;
   VSDTC    = vsdtc;
   VISITNUM = visitno;
   VISIT    = put(visitno, avisitnf.);

   keep STUDYID DOMAIN USUBJID VSSEQ VSTESTCD VSTEST VSPOS VSORRES
        VSORRESU VSSTRESC VSSTRESN VSSTRESU VSBLFL VSDTC VISIT VISITNUM;
run;

proc sort data = sdtm.vs;
   by USUBJID VSTESTCD VSDTC;
run;
