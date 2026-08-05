/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : t_14_3_16_hylaw.sas
  Purpose  : Table 14.3.16 - Hy's Law Cases
  Inputs   : ADAM.ADLB
  Output   : output/t_14_3_16_hylaw.rtf
  Author   : Statistical Programming
  Created  : 2024-02-12
  ----------------------------------------------------------------------------*/

%assert_exists(data=adam.adlb, minobs=1);

/* A potential Hy's Law case is ALT or AST at least 3x ULN together with
   total bilirubin at least 2x ULN and alkaline phosphatase below 2x ULN,
   in the same subject, with no other explanation.

proc sql;
   create table work.peak as
   select USUBJID, TRT01P, TRT01PN,
          max(case when PARAMCD = "ALT"  then AVAL / ANRHI else . end) as PEAK_ALT,
          max(case when PARAMCD = "BILI" then AVAL / ANRHI else . end) as PEAK_BILI,
          max(case when PARAMCD = "ALP"  then AVAL / ANRHI else . end) as PEAK_ALP
   from adam.adlb
   where SAFFL = "Y" and not missing(ANRHI) and ANRHI > 0
   group by USUBJID, TRT01P, TRT01PN;
quit;

data work.hylaw;
   set work.peak;
   length HYLAWFL $1;
   if PEAK_ALT >= 3 and PEAK_BILI >= 2 and PEAK_ALP < 2 then HYLAWFL = "Y";
   else HYLAWFL = "N";
run;

%make_table(data=work.hylaw, out=t_14_3_16_hylaw, num=14.3.16,
            title1=Potential Hy's Law Cases, pop=Safety Population,
            byvar=GRPORD, trtvar=TRT01P, trtn=TRT01PN);
