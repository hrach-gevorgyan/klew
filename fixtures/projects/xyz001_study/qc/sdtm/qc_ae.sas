/*----------------------------------------------------------------------------
  Study    : XYZ001
  Program  : qc_ae.sas
  Purpose  : Independent rebuild of SDTM.AE for QC.
  Inputs   : the adverse event CRF and MedDRA coding
  Output   : QC.AE
  Author   : Statistical Programming (QC)
  Created  : 2023-07-22
  ----------------------------------------------------------------------------
  Built from the SDTM mapping specification, in SQL rather than in the shape
  of the production DATA step. Two people reading one specification and
  writing the same code prove nothing; the point is for a shared misreading
  to show up as a difference.
  ----------------------------------------------------------------------------*/

%assert_exists(data=sdtm.ae, minobs=1);

proc sql;
   create table qc.ae as
   select "&studyid" as STUDYID length = 8,
          "AE" as DOMAIN length = 2,
          c.USUBJID,
          a.aeseq as AESEQ,
          strip(a.aeterm) as AETERM length = 200,
          strip(b.aedecod) as AEDECOD length = 200,
          strip(b.aebodsys) as AEBODSYS length = 200,
          upcase(a.aesevcrf) as AESEV length = 10,
          a.aestdtc as AESTDTC length = 10
   from raw.ae as a
   left join ref.meddra as b
     on upcase(strip(a.aeterm)) = upcase(strip(b.verbatim))
   inner join sdtm.dm as c
     on a.subjid = c.SUBJID
   order by c.USUBJID, AESEQ;
quit;

%qc_compare(base=sdtm.ae, comp=qc.ae, out=qc_ae);
