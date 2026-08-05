/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_dm.sas
  Purpose  : Independent rebuild of SDTM.DM for QC.
  Inputs   : demography and randomisation
  Output   : QC.DM
  Author   : Statistical Programming (QC)
  Created  : 2023-07-21
  ----------------------------------------------------------------------------
  Built from the SDTM mapping specification, in SQL rather than in the shape
  of the production DATA step. Two people reading one specification and
  writing the same code prove nothing; the point is for a shared misreading
  to show up as a difference.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.dm, minobs=1);

proc sql;
   create table qc.dm as
   select "&studyid" as STUDYID length = 8,
          "DM" as DOMAIN length = 2,
          catx("-", "&studyid", put(input(a.siteno, 4.), z4.), a.subjid) as USUBJID length = 20,
          a.subjid as SUBJID length = 8,
          put(input(a.siteno, 4.), z4.) as SITEID length = 4,
          input(a.agecrf, ?? 3.) as AGE,
          upcase(a.sexcrf) as SEX length = 1,
          upcase(a.racecrf) as RACE length = 60,
          upcase(b.plantrt) as ARMCD length = 8
   from raw.demog as a
   left join raw.random as b
     on a.subjid = b.subjid
   order by USUBJID;
quit;

%qc_compare(base=sdtm.dm, comp=qc.dm, out=qc_dm);
