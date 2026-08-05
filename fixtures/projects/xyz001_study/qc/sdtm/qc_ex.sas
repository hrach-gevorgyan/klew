/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_ex.sas
  Purpose  : Independent rebuild of SDTM.EX for QC.
  Inputs   : the dosing CRF
  Output   : QC.EX
  Author   : Statistical Programming (QC)
  Created  : 2023-07-23
  ----------------------------------------------------------------------------
  Built from the SDTM mapping specification, in SQL rather than in the shape
  of the production DATA step. Two people reading one specification and
  writing the same code prove nothing; the point is for a shared misreading
  to show up as a difference.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.ex, minobs=1);

proc sql;
   create table qc.ex as
   select "&studyid" as STUDYID length = 8,
          "EX" as DOMAIN length = 2,
          b.USUBJID,
          a.exseq as EXSEQ,
          strip(a.trtname) as EXTRT length = 40,
          input(a.dosemg, ?? best.) as EXDOSE,
          a.exstdtc as EXSTDTC length = 10,
          a.exendtc as EXENDTC length = 10
   from raw.exposure as a
   inner join sdtm.dm as b
     on a.subjid = b.SUBJID
   order by b.USUBJID, EXSTDTC;
quit;

%qc_compare(base=sdtm.ex, comp=qc.ex, out=qc_ex);
